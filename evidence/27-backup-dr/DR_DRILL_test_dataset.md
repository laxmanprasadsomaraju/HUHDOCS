# Disaster-recovery drill — 2026-12-09T19:46:51Z

Source: `wigmore_test` → restored into fresh database `wigmore_dr_1796845609` and an empty storage directory.

* Backup (pg_dump custom + storage tar, AES-256 GnuPG, SHA-256 manifest): 0 s — size 444K
* Plaintext removed after encryption; ciphertext is not readable as a PostgreSQL dump: yes
* Restore (verify manifest, decrypt, pg_restore, untar): 1 s
* Verification: 1 s — **RTO for this dataset: 2 s**; RPO = time since the last scheduled backup (configure the schedule; see DEPLOYMENT.md)

| table | source rows | restored rows | result |
|---|---|---|---|
| organizations | 219 | 219 | ok |
| users | 273 | 273 | ok |
| documents | 150 | 150 | ok |
| document_versions | 156 | 156 | ok |
| recipients | 72 | 72 | ok |
| audit_events | 902 | 902 | ok |
| quotes | 21 | 21 | ok |
| contracts | 12 | 12 | ok |
| files | 31 | 31 | ok |
| payments | 12 | 12 | ok |
| connectors | 67 | 67 | ok |
| sso_connections | 8 | 8 | ok |

Signed PDFs re-hashed after restore: 21 match, 0 mismatch.

Audit chains (wigmore-api verify-audit on the restored database):
```
OK   06afbd12-1397-4e29-a79d-7f99644e29e2 events=13 Org ac3jjqhs6a
OK   0f06539d-12e4-445e-8047-f438112ef690 events=8 Org 6wwl7bkolc
OK   c17b06de-3c83-4543-836a-1108feb400f6 events=8 Org cez32qu4j9
OK   b81df01b-3668-40b7-a007-47384be9b23a events=1 Org eynorrwnnw
OK   df89e3c5-6ac1-4fbc-bd91-67ca87a4067f events=4 Org swbbhd8fop
OK   ecae8ea7-51a7-45bf-a3c5-0585e5a458f2 events=16 Org eqfmxlxxff
OK   af46dbc8-cd40-4c60-8ae3-afc6a5e0e623 events=3 Org e9etxbhye1
OK   753cbcc0-dc30-4417-840f-690e3e092c15 events=1 Org xpkipjkcsi
OK   ecb480a2-ccc2-4b99-b631-1e845ca8facd events=4 Org z5j8czgytk
OK   88bb4781-2853-4386-b1be-eaa84bf3f1a1 events=16 Org odcvtooysi
OK   7f38407a-8c97-4254-9747-3d0b33e3f6d8 events=3 Org wyua3is9tb
OK   801ddaec-2795-4c87-80ee-467a743f8f48 events=1 Org h8kqlcqcg0
OK   090d43ee-c9fb-4db6-923c-d6de62614958 events=4 Org qo7xdbuemj
OK   3ce9f337-ab40-4e8e-82cf-b36f5b02df72 events=16 Org f0tmmbrbda
OK   eb97e99f-4bcd-430b-a669-a1fbea8d3465 events=3 Org 68mdvqum8e
OK   897d3b16-50b0-434b-ab0b-f2b1e002eb26 events=1 Org md6ur8u5du
OK   4d25e076-d781-4053-883a-083e2554017a events=4 Org egqixaxhkb
OK   6f3422dc-dd14-4401-b76f-048130cda2c2 events=16 Org rndgjidtwi
OK   eee3136b-a0db-4880-bbdc-b87f940af924 events=1 Org quczvqe14q
OK   c3a09378-6bcb-42d7-82fc-0c8c993275fa events=8 Org cxjrvriwen
OK   d462bbd9-f073-4b63-9706-c2472300de3e events=4 Org ywuiphyant
OK   129f6c6a-73fb-4d04-a72b-1897cf51adc4 events=2 Org pjlim17lsr
OK   5a0ad3d3-0ef1-4235-8a5d-1269b20b1d6d events=3 Org 8jc8juao4m
OK   9534a1ea-05d4-4a4d-9f81-69c2b40f103a events=1 Org 8jsb6dqgqb
organisations=219 broken_chains=1
```

Result: FAIL

> **Why "FAIL":** this drill ran against the automated-test database, which contains one organisation
> (`cd79fb94…`, "Org ftp1osdad0") whose audit event #544 was deliberately rewritten by the test
> `audit_chain_detects_tampering` (trigger disabled, details changed to `{"title":"forged"}`).
> The verifier flags exactly that event after the restore (`first_bad=544`) and every other chain
> (218 organisations) verifies. This shows tamper evidence survives backup → encryption → restore.
> The production-shaped drill (`DR_DRILL.md`, demo database) passes.
