use crate::support::{Fixture, Result, bound, cli, digest, git, receipt, set};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn epoch_for(fixture: &Fixture, base: &str, head: &str) -> Result<Value> {
    let output = cli(&[
        "epoch",
        "--repository",
        fixture.root().to_str().ok_or("path")?,
        "--base",
        base,
        "--head",
        head,
        "--policy-root",
        fixture.root().join("policy").to_str().ok_or("path")?,
    ])?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn rev_parse(root: &Path, rev: &str) -> Result<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--verify", rev])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?.trim().to_string())
}

fn retained_receipt(epoch: &Value, source_sha: &str, basis: &str) -> Result<Value> {
    let mut valid = receipt(epoch)?;
    for claim in valid
        .get_mut("claims")
        .and_then(Value::as_array_mut)
        .ok_or("claims")?
    {
        set(claim, "/positive_evidence/origin", json!("retained"))?;
        set(
            claim,
            "/positive_evidence/artifact",
            json!(format!("retained run on PR head {source_sha}")),
        )?;
        set(claim, "/positive_evidence/input_basis", json!(basis))?;
    }
    for witness in valid
        .get_mut("witnesses")
        .and_then(Value::as_array_mut)
        .ok_or("witnesses")?
    {
        set(witness, "/evidence/provenance/origin", json!("retained"))?;
        set(
            witness,
            "/evidence/provenance/artifact",
            json!(format!("retained witness log from PR head {source_sha}")),
        )?;
        set(witness, "/evidence/provenance/input_basis", json!(basis))?;
        set(
            witness,
            "/evidence/red_stdout",
            json!("invalid input rejected\n"),
        )?;
        set(witness, "/evidence/green_stdout", json!("1 test passed\n"))?;
        let evidence_digest = bound(witness.get("evidence").ok_or("evidence")?)?;
        set(witness, "/artifact_digest", json!(evidence_digest))?;
    }
    Ok(valid)
}

#[test]
fn accepts_write_capability_and_unknown_memory_on_stable_candidate() -> Result {
    let fixture = Fixture::new()?;
    let epoch = fixture.epoch()?;
    let mut valid = receipt(&epoch)?;
    set(&mut valid, "/auditor/write_tools_enabled", json!(true))?;
    set(&mut valid, "/auditor/persistent_memory", json!(null))?;
    set(
        &mut valid,
        "/auditor/sandbox_mode",
        json!("workspace-write"),
    )?;
    let result = fixture.gate(&epoch, &valid)?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    std::fs::write(fixture.root().join("Makefile"), "changed during audit")?;
    assert!(!fixture.gate(&epoch, &valid)?.status.success());
    Ok(())
}

#[test]
fn accepts_low_impact_surface_without_artificial_mutations() -> Result {
    let fixture = Fixture::new()?;
    let epoch = fixture.epoch()?;
    let mut valid = receipt(&epoch)?;
    let mut claim = valid.pointer("/claims/3").ok_or("claim")?.clone();
    set(&mut claim, "/impact", json!("low"))?;
    set(&mut valid, "/claims", json!([claim]))?;
    set(&mut valid, "/witnesses", json!([]))?;
    let result = fixture.gate(&epoch, &valid)?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[test]
fn explicit_security_obligation_requires_technical_isolation() -> Result {
    let fixture = Fixture::new()?;
    let epoch = fixture.epoch()?;
    let mut valid = receipt(&epoch)?;
    for enforced in [json!(false), json!(null), json!(true)] {
        set(
            &mut valid,
            "/auditor/isolation",
            json!({
                "requirement": "security policy section 2 prohibits candidate writes",
                "enforced": enforced, "evidence": "host sandbox attestation"
            }),
        )?;
        assert_eq!(
            fixture.gate(&epoch, &valid)?.status.success(),
            enforced == true
        );
    }
    set(&mut valid, "/auditor/isolation/evidence", json!(""))?;
    assert!(!fixture.gate(&epoch, &valid)?.status.success());
    Ok(())
}

#[test]
fn low_impact_cannot_waive_modified_oracle_or_critical_witness() -> Result {
    let fixture = Fixture::new()?;
    let epoch = fixture.epoch()?;
    for kind in ["modified-oracle", "critical-guarantee"] {
        let mut valid = receipt(&epoch)?;
        set(&mut valid, "/claims/3/impact", json!("low"))?;
        set(&mut valid, "/claims/3/kind", json!(kind))?;
        assert!(fixture.gate(&epoch, &valid)?.status.success());
        valid
            .get_mut("witnesses")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("witnesses")?
            .pop();
        assert!(!fixture.gate(&epoch, &valid)?.status.success());
    }
    Ok(())
}

#[test]
fn accepts_traceable_ci_and_retained_observations_but_refuses_missing_basis() -> Result {
    let fixture = Fixture::new()?;
    let epoch = fixture.epoch()?;
    for origin in ["ci", "retained", "author"] {
        let mut valid = receipt(&epoch)?;
        set(
            &mut valid,
            "/claims/3/positive_evidence/origin",
            json!(origin),
        )?;
        assert!(fixture.gate(&epoch, &valid)?.status.success());
        for field in ["artifact", "input_basis", "environment"] {
            let mut missing = valid.clone();
            set(
                &mut missing,
                &format!("/claims/3/positive_evidence/{field}"),
                json!(""),
            )?;
            assert!(!fixture.gate(&epoch, &missing)?.status.success());
        }
    }
    Ok(())
}

#[test]
fn unknown_capabilities_do_not_assert_known_values_or_independence() -> Result {
    let fixture = Fixture::new()?;
    let epoch = fixture.epoch()?;
    let mut valid = receipt(&epoch)?;
    set(&mut valid, "/auditor/write_tools_enabled", json!(null))?;
    set(&mut valid, "/auditor/persistent_memory", json!(null))?;
    assert!(fixture.gate(&epoch, &valid)?.status.success());
    for field in [
        "fresh_session",
        "author_independent",
        "independent_first_pass",
    ] {
        let mut unknown = valid.clone();
        set(&mut unknown, &format!("/auditor/{field}"), json!(null))?;
        assert!(!fixture.gate(&epoch, &unknown)?.status.success());
    }
    Ok(())
}

#[test]
fn accepts_retained_raw_witness_logs_without_current_receipt_markers() -> Result {
    let fixture = Fixture::new()?;
    let epoch = fixture.epoch()?;
    let mut valid = receipt(&epoch)?;
    let witness = valid.pointer_mut("/witnesses/3").ok_or("witness")?;
    set(witness, "/evidence/provenance/origin", json!("retained"))?;
    set(
        witness,
        "/evidence/red_stdout",
        json!("invalid input rejected\n"),
    )?;
    set(witness, "/evidence/green_stdout", json!("1 test passed\n"))?;
    let digest = bound(witness.get("evidence").ok_or("evidence")?)?;
    set(witness, "/artifact_digest", json!(digest))?;
    let result = fixture.gate(&epoch, &valid)?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[test]
fn squash_merge_identical_tree_rejects_pr_epoch_and_accepts_reanchored_retained_evidence() -> Result
{
    let fixture = Fixture::new()?;
    let root = fixture.root();
    let base_sha = rev_parse(root, "base")?;
    let pr_sha = rev_parse(root, "HEAD")?;
    let pr_epoch = epoch_for(&fixture, "base", "HEAD")?;
    let pr_receipt = receipt(&pr_epoch)?;
    assert!(fixture.gate(&pr_epoch, &pr_receipt)?.status.success());

    git(root, &["checkout", "-b", "develop", "base"])?;
    git(root, &["merge", "--squash", "candidate"])?;
    git(root, &["commit", "-m", "squash candidate onto develop"])?;
    let squash_sha = rev_parse(root, "develop")?;
    assert_ne!(pr_sha, squash_sha);
    assert_eq!(
        rev_parse(root, &format!("{pr_sha}^{{tree}}"))?,
        rev_parse(root, &format!("{squash_sha}^{{tree}}"))?
    );

    assert!(!fixture.gate(&pr_epoch, &pr_receipt)?.status.success());

    let squash_epoch = epoch_for(&fixture, &base_sha, "develop")?;
    assert_eq!(
        pr_epoch.pointer("/subject/head_tree_sha"),
        squash_epoch.pointer("/subject/head_tree_sha")
    );
    assert_eq!(
        pr_epoch.pointer("/subject/input_states"),
        squash_epoch.pointer("/subject/input_states")
    );
    assert_ne!(
        pr_epoch.get("subject_digest"),
        squash_epoch.get("subject_digest")
    );

    let tree_sha = squash_epoch
        .pointer("/subject/head_tree_sha")
        .and_then(Value::as_str)
        .ok_or("tree")?;
    let squash_receipt = retained_receipt(
        &squash_epoch,
        &pr_sha,
        &format!("identical tree {tree_sha} and unchanged inputs/environment"),
    )?;
    let result = fixture.gate(&squash_epoch, &squash_receipt)?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[test]
fn destination_advance_before_merge_invalidates_changed_oracle_and_distinguishes_unrelated_control()
-> Result {
    let relevant = Fixture::new()?;
    let rel_root = relevant.root();
    let rel_pr_sha = rev_parse(rel_root, "HEAD")?;
    let rel_pr_epoch = epoch_for(&relevant, "base", "HEAD")?;
    git(rel_root, &["checkout", "-b", "develop", "base"])?;
    fs::write(rel_root.join("required.cfg"), "REQUIRED_KEY=v2\n")?;
    git(rel_root, &["add", "required.cfg"])?;
    git(rel_root, &["commit", "-m", "destination changes input"])?;
    let rel_d2 = rev_parse(rel_root, "develop")?;
    git(rel_root, &["merge", "--squash", "candidate"])?;
    fs::write(rel_root.join("Makefile"), "new-integrated")?;
    git(rel_root, &["add", "Makefile"])?;
    git(
        rel_root,
        &["commit", "-m", "squash onto advanced destination"],
    )?;
    let rel_squash_epoch = epoch_for(&relevant, &rel_d2, "develop")?;
    assert_ne!(
        rel_pr_epoch.pointer("/subject/head_tree_sha"),
        rel_squash_epoch.pointer("/subject/head_tree_sha")
    );
    let mut stale_target_receipt = retained_receipt(
        &rel_squash_epoch,
        &rel_pr_sha,
        "attempted reuse across relevant oracle change",
    )?;
    for witness in stale_target_receipt
        .get_mut("witnesses")
        .and_then(Value::as_array_mut)
        .ok_or("witnesses")?
    {
        set(witness, "/mutant/targets/0/before_content", json!("new"))?;
        set(
            witness,
            "/mutant/targets/0/before_digest",
            json!(digest(b"new")),
        )?;
        let targets_digest = bound(witness.pointer("/mutant/targets").ok_or("targets")?)?;
        let mutant_digest = bound(witness.get("mutant").ok_or("mutant")?)?;
        set(witness, "/mutant_digest", json!(mutant_digest))?;
        set(witness, "/evidence/targets_digest", json!(targets_digest))?;
        let evidence_digest = bound(witness.get("evidence").ok_or("evidence")?)?;
        set(witness, "/artifact_digest", json!(evidence_digest))?;
    }
    assert!(
        !relevant
            .gate(&rel_squash_epoch, &stale_target_receipt)?
            .status
            .success()
    );

    let control = Fixture::new()?;
    let ctrl_root = control.root();
    let ctrl_pr_sha = rev_parse(ctrl_root, "HEAD")?;
    let ctrl_pr_epoch = epoch_for(&control, "base", "HEAD")?;
    git(ctrl_root, &["checkout", "-b", "develop", "base"])?;
    fs::write(ctrl_root.join("unrelated.txt"), "control change\n")?;
    git(ctrl_root, &["add", "unrelated.txt"])?;
    git(ctrl_root, &["commit", "-m", "unrelated destination change"])?;
    let ctrl_d2 = rev_parse(ctrl_root, "develop")?;
    git(ctrl_root, &["merge", "--squash", "candidate"])?;
    git(
        ctrl_root,
        &["commit", "-m", "squash onto unrelated destination change"],
    )?;
    let ctrl_squash_epoch = epoch_for(&control, &ctrl_d2, "develop")?;
    assert_ne!(
        ctrl_pr_epoch.pointer("/subject/head_tree_sha"),
        ctrl_squash_epoch.pointer("/subject/head_tree_sha")
    );
    assert_eq!(
        ctrl_pr_epoch.pointer("/subject/path_states"),
        ctrl_squash_epoch.pointer("/subject/path_states")
    );
    let ctrl_receipt = retained_receipt(
        &ctrl_squash_epoch,
        &ctrl_pr_sha,
        "destination advance touched only unrelated.txt; Makefile and check inputs unchanged",
    )?;
    let result = control.gate(&ctrl_squash_epoch, &ctrl_receipt)?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[test]
fn destination_advance_after_merge_separates_squash_commit_from_later_head() -> Result {
    let fixture = Fixture::new()?;
    let root = fixture.root();
    let base_sha = rev_parse(root, "base")?;

    git(root, &["checkout", "-b", "develop", "base"])?;
    git(root, &["merge", "--squash", "candidate"])?;
    git(root, &["commit", "-m", "squash merge"])?;
    let squash_sha = rev_parse(root, "develop")?;
    let squash_epoch = epoch_for(&fixture, &base_sha, "develop")?;
    let squash_receipt = receipt(&squash_epoch)?;
    assert!(
        fixture
            .gate(&squash_epoch, &squash_receipt)?
            .status
            .success()
    );

    fs::write(root.join("Makefile"), "broken-later")?;
    git(root, &["add", "Makefile"])?;
    git(root, &["commit", "-m", "later develop commit breaks check"])?;
    let later_sha = rev_parse(root, "develop")?;
    assert_ne!(squash_sha, later_sha);

    assert!(
        !fixture
            .gate(&squash_epoch, &squash_receipt)?
            .status
            .success()
    );

    let wrong_checkout = cli(&[
        "epoch",
        "--repository",
        root.to_str().ok_or("path")?,
        "--base",
        &base_sha,
        "--head",
        &squash_sha,
        "--policy-root",
        root.join("policy").to_str().ok_or("path")?,
    ])?;
    assert!(!wrong_checkout.status.success());

    let later_epoch = epoch_for(&fixture, &base_sha, "develop")?;
    git(root, &["checkout", "--detach", &squash_sha])?;
    let detached_squash_epoch = epoch_for(&fixture, &base_sha, &squash_sha)?;
    assert_eq!(
        detached_squash_epoch.pointer("/subject/head_sha"),
        Some(&json!(squash_sha))
    );
    assert_eq!(
        later_epoch.pointer("/subject/head_sha"),
        Some(&json!(later_sha))
    );
    assert_ne!(
        detached_squash_epoch.pointer("/subject/head_tree_sha"),
        later_epoch.pointer("/subject/head_tree_sha")
    );
    assert!(
        fixture
            .gate(&detached_squash_epoch, &receipt(&detached_squash_epoch)?)?
            .status
            .success()
    );
    Ok(())
}
