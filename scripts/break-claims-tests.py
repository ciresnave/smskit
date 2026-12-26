"""Hand breaks for the claims-census tests: tests/real_providers.rs (README claims 4, 9)
and tests/config_load_order.rs (claim 16).

Run as ONE ticket from the repo root:
  RUSTC_WRAPPER= python C:/Projects/tools/build-slot.py -- python scripts/break-claims-tests.py <repo-root>

Control first: `--list` must show N>0 tests and the clean run must be all green.
Then each mutation (all, or only those whose label starts with argv[2]) is applied to code above `#[cfg(test)]` (or to src/config.rs), the anchor must
match exactly once, the named tests must go red, and the file is restored afterwards.
"""
import os, re, subprocess, sys

root = sys.argv[1]
env = dict(os.environ, RUSTC_WRAPPER="")
TESTS = ["--test", "real_providers", "--test", "config_load_order"]
P = "plivo_send_posts_json"
T = "twilio_send_posts_a_form"

def sns_name(s):
    m = re.search(r'(fn provider\(&self\) -> &\'static str \{\s*)"aws-sns"', s)
    assert m, "sns provider anchor"
    return s[:m.start()] + m.group(1) + '"aws-sns-x"' + s[m.end():]

# (label, file, anchor-or-callable, replacement, test-name fragments that must be red, only-code-above-cfg-test)
M = [
 ("PLIVO_PATH", "crates/sms-plivo/src/lib.rs", '"{}/v1/Account/{}/Message/"', '"{}/v1/Account/{}/Messages/"', [P], True),
 ("PLIVO_NO_AUTH", "crates/sms-plivo/src/lib.rs", ".basic_auth(&self.auth_id, Some(&self.auth_token))", "", [P], True),
 ("PLIVO_ID_KEY", "crates/sms-plivo/src/lib.rs", '.get("message_uuid")', '.get("message_uuid_x")', [P], True),
 ("PLIVO_ERR_STATUS_IGNORED", "crates/sms-plivo/src/lib.rs", "if !res.status().is_success()", "if false", ["plivo_send_reports"], True),
 ("PLIVO_NAME", "crates/sms-plivo/src/lib.rs", 'const PROVIDER: &str = "plivo";', 'const PROVIDER: &str = "plivo-x";', ["the_three_providers", "each_real_provider"], True),
 ("TWILIO_PATH", "crates/sms-twilio/src/lib.rs", '"{}/2010-04-01/Accounts/{}/Messages.json"', '"{}/2010-04-01/Accounts/{}/Message.json"', [T], True),
 ("TWILIO_FORM_AS_JSON", "crates/sms-twilio/src/lib.rs", ".form(&payload)", ".json(&payload)", [T], True),
 ("TWILIO_NO_AUTH", "crates/sms-twilio/src/lib.rs", ".basic_auth(&self.account_sid, Some(&self.auth_token))", "", [T], True),
 ("TWILIO_SID_KEY", "crates/sms-twilio/src/lib.rs", '.get("sid")', '.get("sid_x")', [T], True),
 ("TWILIO_ERR_STATUS_IGNORED", "crates/sms-twilio/src/lib.rs", "if !res.status().is_success()", "if false", ["twilio_send_reports"], True),
 ("TWILIO_NAME", "crates/sms-twilio/src/lib.rs", 'const PROVIDER: &str = "twilio";', 'const PROVIDER: &str = "twilio-x";', ["the_three_providers", "each_real_provider"], True),
 ("SNS_NAME", "crates/sms-aws-sns/src/lib.rs", sns_name, None, ["the_three_providers", "each_real_provider"], True),
 ("CONFIG_ENV_SEPARATOR", "src/config.rs", '.separator("__")', '.separator("-")', ["load_applies"], False),
 ("CONFIG_NO_LOCAL_FILE", "src/config.rs", '.add_source(File::with_name("config/local").required(false))', "", ["load_applies"], False),
 ("CONFIG_NO_RUN_MODE_FILE", "src/config.rs", '.add_source(File::with_name(&format!("config/{}", run_mode)).required(false))', "", ["load_applies"], False),
 ("CONFIG_NO_DEFAULT_FILE", "src/config.rs", '.add_source(File::with_name("config/default").required(false))', "", ["load_applies"], False),
]

def cargo(*args):
    p = subprocess.run(["cargo", "test", *args], cwd=root, env=env, capture_output=True, text=True)
    out = p.stdout + p.stderr
    return p.returncode, out

def red_ok(out):
    return (sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M))),
            len(re.findall(r"^test \S+ \.\.\. ok", out, re.M)),
            "could not compile" not in out)

rc, out = cargo(*TESTS, "--", "--list")
listed = len(re.findall(r"^\S+: test$", out, re.M))
print(f"CONTROL --list: {listed} tests listed", flush=True)
rc, out = cargo(*TESTS)
red, ok, comp = red_ok(out)
clean = rc == 0 and not red and ok == listed and listed > 0
print(f"CONTROL run: rc={rc} ok={ok} red={red} -> {'CLEAN' if clean else 'NOT CLEAN'}", flush=True)
if not clean:
    sys.exit(2)

bad = 0
per_file = {}
only = sys.argv[2] if len(sys.argv) > 2 else ""
for label, rel, anchor, repl, expect, above in M:
    if not label.startswith(only):
        continue
    path = os.path.join(root, rel)
    with open(path, newline="") as f:
        orig = f.read()
    cut = orig.rindex("#[cfg(test)]") if above else len(orig)
    head, tail = orig[:cut], orig[cut:]
    if callable(anchor):
        mutated = anchor(head) + tail
    else:
        n = head.count(anchor)
        if n != 1:
            print(f"{label:26} ANCHOR MATCHES {n}x (need 1) -> NOT RUN", flush=True)
            bad += 1
            continue
        mutated = head.replace(anchor, repl) + tail
    assert mutated != orig, label
    try:
        with open(path, "w", newline="") as f:
            f.write(mutated)
        rc, out = cargo(*TESTS)
    finally:
        with open(path, "w", newline="") as f:
            f.write(orig)
    red, ok, comp = red_ok(out)
    missing = [k for k in expect if not any(k in r for r in red)]
    verdict = "RED AS PREDICTED" if comp and rc != 0 and not missing else ("DID NOT COMPILE" if not comp else f"NOT RED: {missing}")
    if verdict != "RED AS PREDICTED":
        bad += 1
    s = per_file.setdefault(rel, [0, 0])
    s[1] += 1
    s[0] += verdict == "RED AS PREDICTED"
    print(f"{label:26} red={red} -> {verdict}", flush=True)
for rel, (c, n) in per_file.items():
    print(f"TOTAL {rel}: {c}/{n} caught")
print("TOTAL PROBLEMS:", bad)
sys.exit(1 if bad else 0)
