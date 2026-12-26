"""Hand breaks for the web adapter request tests (smskit#5).

Run as ONE ticket from a checkout that has the adapter tests:
  RUSTC_WRAPPER= python C:/Projects/tools/build-slot.py -- python scripts/break-adapter-tests.py <repo-root>

For each adapter: a clean control run first (must be all green), then three mutations,
each applied to the code above `#[cfg(test)]` only, anchor must match exactly once.
Each mutation must turn the named tests red, and the file is restored afterwards.
Prints one line per case: crate, mutation, red tests by name, verdict.
"""
import re, subprocess, sys, os

root = sys.argv[1]
env = dict(os.environ, RUSTC_WRAPPER="")

# (crate, mutation, anchor, replacement)
STATUS = ("STATUS_ALWAYS_200", "response.status.as_u16()", "200u16")
HEADERS = ("HEADERS_DROPPED", "generic_headers, &body", "Vec::new(), &body")
CTYPE = {
    "axum": ("CONTENT_TYPE_PLAIN", "[(axum::http::header::CONTENT_TYPE, response.content_type)]", '[(axum::http::header::CONTENT_TYPE, "text/plain")]'),
    "actix": ("CONTENT_TYPE_PLAIN", ".content_type(response.content_type.as_str())", '.content_type("text/plain")'),
    "warp": ("CONTENT_TYPE_PLAIN", '"content-type", response.content_type)', '"content-type", "text/plain")'),
    "poem": ("CONTENT_TYPE_PLAIN", '.header("content-type", response.content_type)', '.header("content-type", "text/plain")'),
    "hyper": ("CONTENT_TYPE_PLAIN", '.header("content-type", response.content_type)', '.header("content-type", "text/plain")'),
    "tide": ("CONTENT_TYPE_PLAIN", "tide::http::mime::JSON", "tide::http::mime::PLAIN"),
    "rocket": ("CONTENT_TYPE_PLAIN", '"application/json" => rocket::http::ContentType::JSON,', '"application/json" => rocket::http::ContentType::Plain,'),
}
# test-name fragments that must be red for each mutation
EXPECT = {
    "STATUS_ALWAYS_200": ["unknown_provider", "failed_verification", "headers_reach"],
    "HEADERS_DROPPED": ["headers_reach"],
    "CONTENT_TYPE_PLAIN": ["known_provider"],
}

def run(crate):
    p = subprocess.run(["cargo", "test", "-p", f"sms-web-{crate}", "--lib"], cwd=root, env=env,
                       capture_output=True, text=True)
    out = p.stdout + p.stderr
    red = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M)))
    ok = len(re.findall(r"^test \S+ \.\.\. ok", out, re.M))
    compiled = "could not compile" not in out
    return p.returncode, red, ok, compiled

bad = 0
for crate in ["axum", "actix", "warp", "poem", "tide", "rocket", "hyper"]:
    path = os.path.join(root, "crates", f"sms-web-{crate}", "src", "lib.rs")
    with open(path, newline="") as f:
        orig = f.read()
    cut = orig.index("#[cfg(test)]")
    head, tail = orig[:cut], orig[cut:]
    rc, red, ok, comp = run(crate)
    ctl = rc == 0 and not red and ok > 0
    print(f"{crate:7} CONTROL            rc={rc} ok={ok} red={red} -> {'CLEAN' if ctl else 'NOT CLEAN'}", flush=True)
    if not ctl:
        bad += 1
        continue
    hdr = HEADERS if crate != "rocket" else ("HEADERS_DROPPED", "extracted.0, &body.0", "Vec::new(), &body.0")
    for name, anchor, repl in (STATUS, hdr, CTYPE[crate]):
        n = head.count(anchor)
        if n != 1:
            print(f"{crate:7} {name:19} ANCHOR MATCHES {n}x (need 1) -> NOT RUN", flush=True)
            bad += 1
            continue
        try:
            with open(path, "w", newline="") as f:
                f.write(head.replace(anchor, repl) + tail)
            rc, red, ok, comp = run(crate)
        finally:
            with open(path, "w", newline="") as f:
                f.write(orig)
        keys = ["declared_json"] if (crate == "axum" and name == "CONTENT_TYPE_PLAIN") else EXPECT[name]
        missing = [k for k in keys if not any(k in r for r in red)]
        extra = [r for r in red if not any(k in r for k in keys)]
        verdict = "RED AS PREDICTED" if comp and rc != 0 and not missing else ("DID NOT COMPILE" if not comp else f"NOT RED: {missing}")
        if verdict != "RED AS PREDICTED":
            bad += 1
        print(f"{crate:7} {name:19} red={red} extra={extra} -> {verdict}", flush=True)
print("TOTAL PROBLEMS:", bad)
sys.exit(1 if bad else 0)
