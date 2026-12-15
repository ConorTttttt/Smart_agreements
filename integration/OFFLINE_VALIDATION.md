# v0.3.0 pre-Holonix verification update

The Rhai script, signatures and agreement semantics remain unchanged. This branch adds off-chain verification only; it is not an engine-compatible release certification.

## Run without Holonix

```bash
python3 -m unittest discover -s tests -p 'test_v03_*.py' -v
python3 -m unittest discover -s tests -p 'test_export_audit.py' -v
python3 -m unittest discover -s tests -p 'test_combined_lifecycle.py' -v
```

33 tests passed in the local Python environment, including 20,000 split arithmetic comparisons and 200 randomised 81-step lifecycles (16,200 transitions) checked against an independent arbitrary-precision ledger oracle. The 20 older v0.2 model tests remain in the repository, but were not rerun in this pass. Reference models cannot prove actual Rhai or ledger behaviour.

## Verify published code and rules before funding

Use fresh authenticated JSON exports of SmartAgreementExt and CodeTemplateExt, and their independently verified action IDs. The export audit checks the IDs, strict input rules/roles, exact MessagePack-encoded execution code, version, engine, options and schemas, rejecting duplicate JSON keys and nonfinite constants. It handles the serde unit-variant string representation and the library's tagged-null example representation for Default, ExecutorProvided and Rhai. HoloHash format checks are structural only.

```bash
python3 tools/facility_audit.py terms.json "$TEMPLATE_ID" "$AGREEMENT_ID" agreement.json template.json
```

A passing audit compares supplied exports to the reviewed local files. It cannot prove their authenticity, current state, absence of prior runs, actual unit precision/conservation, or identity on a live network. The fulfilled flag is not evidence of a fresh revolving agreement. Independently authenticate the exports and inspect actual state and unit definitions before funding.

## Still required

Native RAVE and full-arc conductor tests; adversarial replays, timestamp bounds, parking and reclaim behaviour, and source-chain recovery. Do not deploy with real funds. See ENGINE_RECOVERY.md and README.md. No changes to upstream Unyt, no executor succession or new financial semantics in this branch.
