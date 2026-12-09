# Disaster-recovery drill — 2026-12-09T19:46:41Z

Source: `wigmore` → restored into fresh database `wigmore_dr_1796845598` and an empty storage directory.

* Backup (pg_dump custom + storage tar, AES-256 GnuPG, SHA-256 manifest): 2 s — size 84K
* Plaintext removed after encryption; ciphertext is not readable as a PostgreSQL dump: yes
* Restore (verify manifest, decrypt, pg_restore, untar): 0 s
* Verification: 1 s — **RTO for this dataset: 1 s**; RPO = time since the last scheduled backup (configure the schedule; see DEPLOYMENT.md)

| table | source rows | restored rows | result |
|---|---|---|---|
| organizations | 2 | 2 | ok |
| users | 6 | 6 | ok |
| documents | 18 | 18 | ok |
| document_versions | 19 | 19 | ok |
| recipients | 11 | 11 | ok |
| audit_events | 104 | 104 | ok |
| quotes | 6 | 6 | ok |
| contracts | 5 | 5 | ok |
| files | 0 | 0 | ok |
| payments | 2 | 2 | ok |
| connectors | 0 | 0 | ok |
| sso_connections | 0 | 0 | ok |

Signed PDFs re-hashed after restore: 0 match, 0 mismatch.

Audit chains (wigmore-api verify-audit on the restored database):
```
OK   6057c025-ec9c-487c-8399-0bad116c2bef events=98 Wigmore Demo Ltd
OK   4ebb2f05-ef38-4dce-8534-befc3cc4ff42 events=6 Northwind Legal GmbH
organisations=2 broken_chains=0
```

Result: PASS
