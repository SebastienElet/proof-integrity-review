# Review Surfaces

Select the surfaces the diff actually changes. The classifier is a routing aid, not a complete
inventory of verification behavior.

| Surface                      | Relevant evidence                                                                                                                                                                                                 |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| CI and task routing          | Native schema/configuration inspection, resolved invocation paths, the exact SHA evaluated by the entry point, and an executed fault showing the intended check is reached. Compare PR and destination-branch execution when their contracts differ, and distinguish manual overrides from enabled, missing/disabled or stale-ref post-merge triggers. |
| File discovery               | The independently defined eligible set and files actually checked. Exercise an otherwise omitted eligible file; filenames, renames, deletions, and empty discovery can change coverage.                           |
| Test oracles                 | A representative broken behavior rejected by the actual test, then restored success. A receipt-schema test cannot stand in for a test of the product.                                                             |
| Whole-tree gates             | Evidence on the integrated candidate when destination changes affect the invariant. A green isolated branch is not integrated-tree evidence; compare PR head, squash commit and later destination heads explicitly. |
| Caches                       | Identify readers, writers, keys, restore/upload ordering, and relevant inputs. Use a cold or invalidated run when a cache hit or skipped step could hide the changed behavior.                                    |
| Tool versions and environment | One canonical pin where possible; native execution or rendering evidence for affected semantics. A local substitute does not establish the real post-merge environment; record what runs with and without required runtime prerequisites prove. |
| Concurrent runs              | Exercise simultaneous runs when resource names, ports, temporary paths, or caches can collide. Separate successful sequential runs do not establish isolation.                                                    |
| Normative document structure | Render or parse the structure when the claim depends on it. Formatting alone does not show that a row remains inside a table. Route domain authority claims through the existing domain audit workflow.           |
| Agent review policy          | Use a concrete violating scenario and a safe counterexample. Record the tested host, context, outcome, and limitations; a scenario file alone is not an executed evaluation.                                      |

## Post-merge and squash replay

When a PR changes a mechanism whose normal entry point targets a destination branch, record the
command, evaluated SHA, relevant inputs, whether the check actually ran and the verdict per
revision:

| Replay condition | What carries forward | What still needs verification |
| --- | --- | --- |
| Entry point reads the destination branch | Pre-merge PR-head runs show check behavior on the PR tree; an earlier run against old destination only records that pre-merge revision. | Run the normal destination entry point after updating the destination ref and record the exact evaluated SHA. |
| Squash merge with identical trees | Distinct commit IDs with identical trees preserve equivalent check and witness evidence with original PR provenance when environment and operating conditions match. | Run any destination entry point, trigger or environment check not exercised pre-merge. |
| Destination advances before merge | Unrelated destination changes leave unchanged relevant-input evidence reusable after comparing the diff; relevant input or oracle changes invalidate PR-only integrated results. | Rerun the affected integrated check on the squash commit whenever a relevant input or oracle changed. |
| Destination advances after merge | Evidence observed at the exact squash commit stays bound to that SHA and does not project onto later destination heads. | Re-anchor and rerun on the later destination head; distinguish a later regression from the squash commit. |
| Pre-merge override vs actual trigger | Manual or override runs show check logic only, never normal post-merge trigger operation. | Exercise the normal post-merge trigger against an up-to-date destination ref; treat missing/disabled triggers and stale local refs as unverified even on exit 0. |
| Green CI without execution | Skipped or cache-restored aggregate runs carry forward no execution evidence. | Run a cold/uncached execution on the integrated revision plus a representative fault rejection. |
| Environment changes | Local-substitute passes prove neither the real oracle nor runtime prerequisites; runs without a prerequisite prove only the missing-prerequisite behavior. | Run the real post-merge entry point with required runtime prerequisites and scope each claim to its observed environment. |

For every high-impact claim retain the actual fault, expected refusal, observed refusal, restoration,
and observed success. If the experiment is unsafe or unavailable, report the gap instead of adding
a substitute assertion that cannot exercise the claimed mechanism.
