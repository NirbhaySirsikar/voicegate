# Closegate approval for job deletion

By default Voicegate deletes jobs as before. To require sign-off, upgrade the
control plane first, then point the API process's `VOICEGATE_CONFIG` at a TOML
file containing this section and restart the API.

```toml
[closegate]
gate_url = "http://127.0.0.1:8765"
timeout_ms = 2000
```

Use the origin of a trusted Closegate server. Use HTTPS outside loopback.
Set `CLOSEGATE_TOOL_GATE_MAP` on that server to a YAML file matching
[Closegate's records hook](https://github.com/esploro-group/closegate/tree/main/examples/records-hook).

```yaml
tools:
  "voicegate.read_transcript":
    effect: read
  "voicegate.delete_job":
    effect: write
    require_approval: true
  "voicegate.export_bundle":
    effect: write
    require_approval: true
  "voicegate.release_hold":
    effect: write
    require_approval: true
  "voicegate.*":
    effect: deny
```

Only `DELETE /jobs/{id}` calls the gate today. The other entries show the
shared policy map. Exports and legal-hold release are follow-ups.

```sh
curl -i -X DELETE "$VOICEGATE_URL/jobs/$JOB_ID" \
  -H "Authorization: Bearer $VOICEGATE_API_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"reason":"Retention period expired"}'
```

The reason is optional and defaults to an empty string. After tenant and
job-state checks, Voicegate posts `voicegate.delete_job` to `/gate/tool-call`
with the job ID, tenant and reason. The harness is `voicegate`. The control
plane supplies the API key's database ID for `X-Actor-Id: service:<key_id>`.
Neither the bearer secret nor a caller-supplied actor is forwarded.

- **204** means the gate allowed the deletion and Voicegate completed it.
- **403** includes the denial reason and rule text. The job remains.
- **202** includes a `request_id`. Another reviewer can approve it with
  `CLOSEGATE_ACTOR_ID=human:reviewer closegate-engine toolgate approve REQUEST_ID --rationale "Retention checked"`.
  Retry the identical DELETE with the same key after approval.
- **503** leaves the job in place if the authenticated key ID is missing,
  the gate times out, cannot be reached, returns a non-2xx or invalid response,
  or Voicegate cannot save the decision.

Before deletion, each valid decision is written to the job bucket at
`audit/closegate/<job_id>/<uuid>.json`. This prefix survives deletion of
`jobs/<job_id>/`. Grant the API write access and restrict access to the
evidence, which includes the reason, actor, time, tenant, job ID,
`closegate.decision` and `closegate.audit_id`. The decision records approval,
not proof that storage cleanup succeeded.
