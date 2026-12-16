"""Reverify the completed capture-input audit against the exact receipt digests."""
import hashlib
import json
from pathlib import Path
B = Path(__file__).resolve().parents[2]; O = B / 'out/T30'
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
audit = json.loads((O / 'capture-input-audit-v1.json').read_text())
assert audit['pass_all'] and audit['genuine_shards'] == 16 and audit['baseline_files'] == 87
assert audit['capture_pid_stopped'] == json.loads((O / 'captures-v1.json').read_text())['pid']
assert sha(O / 'captures-v1.json') == audit['capture_receipt_sha256']
assert sha(O / 'capture-drives-v1.jsonl') == audit['drive_journal_sha256']
assert sha(O / 'capture-inputs-v1.json') == audit['source_manifest_sha256']
assert sha(O / 'audit_capture.py') == audit['script_sha256']
assert sha(B / '.cache/T30-baseline/baseline-snapshot-v1.json') == audit['baseline_snapshot_sha256']
print('Capture audit receipt verified:', audit['input_bindings'], 'inputs,', audit['genuine_shards'], 'shards,', audit['drives'], 'drive')
