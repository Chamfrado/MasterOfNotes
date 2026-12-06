// Release check (T-022-23): verifies a downloaded release (draft or published) against the
// repository at a git ref, without running anything from it.
//
//   gh release download vX.Y.Z --dir <folder>
//   node apps/desktop/src-tauri/scripts/verify-release.mjs <folder> [--ref <git ref>]
//
// Prints ✅/❌ per item and exits != 0 if any fails. Expected values come from the repo at --ref
// (default HEAD): updater public key (tauri.conf.json), ONNX Runtime SHA-256
// (fetch-onnxruntime.mjs) and the versions. Needs Node ≥ 22 and 7-Zip (PATH, SEVEN_ZIP or the
// default install folder) to open the NSIS installer.
import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

const args = process.argv.slice(2);
const refAt = args.indexOf("--ref");
const ref = refAt >= 0 ? args.splice(refAt, 2)[1] : "HEAD";
const dir = args[0];
if (!dir || !existsSync(dir)) {
  console.error("uso: node verify-release.mjs <pasta do release> [--ref <git ref>]");
  process.exit(2);
}

let failed = 0;
const check = (ok, what, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "✅" : "❌"} ${what}${detail ? ` — ${detail}` : ""}`);
  return ok;
};
const atRef = (file) => execFileSync("git", ["show", `${ref}:${file}`], { encoding: "utf8", maxBuffer: 1 << 26 });
const sha256 = (buf) => createHash("sha256").update(buf).digest("hex");

// ---------- files ----------
const files = readdirSync(dir);
const setups = files.filter((f) => /_x64-setup\.exe$/.test(f));
check(files.includes("latest.json"), "latest.json presente");
check(setups.length === 1, "um instalador *_x64-setup.exe", setups.join(", ") || "nenhum");
const setup = setups[0];
check(setup && files.includes(`${setup}.sig`), "assinatura .sig do instalador presente");
if (!files.includes("latest.json") || !setup) process.exit(1);

// ---------- versions ----------
const latest = JSON.parse(readFileSync(path.join(dir, "latest.json"), "utf8"));
const version = latest.version?.replace(/^v/, "");
const versions = {
  "apps/desktop/package.json": JSON.parse(atRef("apps/desktop/package.json")).version,
  "tauri.conf.json": JSON.parse(atRef("apps/desktop/src-tauri/tauri.conf.json")).version,
  "Cargo.toml (workspace)": /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(atRef("Cargo.toml"))?.[1],
  "Cargo.lock (master-of-notes)": /name = "master-of-notes"\nversion = "([^"]+)"/.exec(atRef("Cargo.lock"))?.[1],
  "CHANGELOG (primeira versão)": /^## \[(\d+\.\d+\.\d+[^\]]*)\]/m.exec(atRef("CHANGELOG.md"))?.[1],
};
for (const [where, v] of Object.entries(versions)) {
  check(v === version, `versão ${where} = latest.json`, `${v} vs ${version}`);
}
check(setup.includes(`_${version}_`), "versão no nome do instalador", setup);

// ---------- latest.json ↔ files ----------
const win = latest.platforms?.["windows-x86_64"];
const sigText = readFileSync(path.join(dir, `${setup}.sig`), "utf8").trim();
check(!!win, "latest.json tem windows-x86_64");
check(
  win?.url === `https://github.com/Chamfrado/MasterOfNotes/releases/download/v${version}/${setup}`,
  "URL do latest.json aponta para o instalador desta versão",
  win?.url,
);
check(win?.signature?.trim() === sigText, "assinatura do latest.json = arquivo .sig");

// ---------- minisign signature ----------
// Both the key and the signature are base64 of minisign text; their 2nd line is base64 of
// algorithm (2 bytes) + key id (8, little-endian) + key (32) or signature (64).
const minisign = (b64) => Buffer.from(b64, "base64").toString("utf8").split("\n");
const keyLines = minisign(JSON.parse(atRef("apps/desktop/src-tauri/tauri.conf.json")).plugins.updater.pubkey);
const key = Buffer.from(keyLines[1], "base64");
const keyId = (b) => Buffer.from(b.subarray(2, 10)).reverse().toString("hex").toUpperCase();
const sigLines = minisign(sigText);
const sig = Buffer.from(sigLines[1], "base64");
check(keyId(sig) === keyId(key), "assinatura feita pela chave do app", `keyid ${keyId(sig)} (chave ${keyId(key)})`);
const publicKey = createPublicKey({
  key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10, 42)]),
  format: "der",
  type: "spki",
});
const installer = readFileSync(path.join(dir, setup));
const algo = sig.subarray(0, 2).toString("latin1");
const signed = algo === "ED" ? createHash("blake2b512").update(installer).digest() : installer;
check(verify(null, signed, publicKey, sig.subarray(10, 74)), "assinatura Ed25519 válida para o instalador", algo);
const trusted = sigLines[2]?.replace(/^trusted comment: /, "") ?? "";
const globalSig = Buffer.from(sigLines[3] ?? "", "base64");
check(
  globalSig.length === 64 && verify(null, Buffer.concat([sig.subarray(10, 74), Buffer.from(trusted)]), publicKey, globalSig),
  "comentário confiável da assinatura íntegro",
  trusted,
);

// ---------- installer contents ----------
const sevenZip = [process.env.SEVEN_ZIP, "7z", "C:\\Program Files\\7-Zip\\7z.exe"].find((p) => {
  try {
    return p && (execFileSync(p, ["i"], { stdio: "ignore" }), true);
  } catch {
    return false;
  }
});
if (check(!!sevenZip, "7-Zip disponível para abrir o instalador")) {
  const out = mkdtempSync(path.join(tmpdir(), "mon-release-"));
  try {
    execFileSync(sevenZip, ["x", "-y", `-o${out}`, path.join(dir, setup)], { stdio: "ignore" });
    const all = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) =>
      e.isDirectory() ? all(path.join(d, e.name)) : [path.join(d, e.name)]);
    const extracted = all(out);
    const find = (name) => extracted.find((f) => path.basename(f).toLowerCase() === name.toLowerCase());
    const dll = find("onnxruntime.dll");
    const pinned = /const SHA256 = "([0-9a-f]{64})"/.exec(atRef("apps/desktop/src-tauri/scripts/fetch-onnxruntime.mjs"))?.[1];
    const got = dll && sha256(readFileSync(dll));
    check(!!dll && got === pinned, "onnxruntime.dll com o SHA-256 fixado", dll ? `${got?.slice(0, 8)}… vs ${pinned?.slice(0, 8)}…` : "ausente");
    const notices = find("THIRD-PARTY-NOTICES.txt");
    const size = notices ? statSync(notices).size : 0;
    check(size > 0, "THIRD-PARTY-NOTICES.txt presente e não vazio", notices ? `${size} bytes` : "ausente");
    check(!!find("master-of-notes.exe"), "executável do app no instalador");
    // T-022-29: only the app, its two resources and NSIS's own plugins (no .pdb, tests,
    // fixtures, embedded WebView2 installer…). A new bundled file must be added here.
    const allowed = new Set(["master-of-notes.exe", "onnxruntime.dll", "third-party-notices.txt"]);
    const unexpected = extracted
      .map((f) => path.relative(out, f))
      .filter((rel) => !rel.startsWith("$PLUGINSDIR") && !allowed.has(rel.toLowerCase()));
    check(unexpected.length === 0, "instalador só com os arquivos esperados", unexpected.join(", ") || "app + 2 recursos + plugins do NSIS");
    // Key material, not names: a PEM private key block, or a minisign/rsign secret key file as
    // text or base64 (the Tauri signing key). rustls ships PEM labels ("RSA PRIVATE KEY") as
    // plain strings, so a bare label is not a leak.
    const secret = new RegExp(
      [
        "-----BEGIN [A-Z ]*PRIVATE KEY-----",
        "encrypted secret key",
        "dW50cnVzdGVkIGNvbW1lbnQ6IHJzaWduIGVuY3J5cHRlZCBzZWNyZXQga2V5",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIGVuY3J5cHRlZCBzZWNyZXQga2V5",
      ].join("|"),
    );
    const leaks = extracted.filter((f) => secret.test(readFileSync(f).toString("latin1")));
    check(leaks.length === 0, "nenhuma chave privada no instalador", leaks.map((f) => path.relative(out, f)).join(", "));
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
}

console.log(failed ? `\n${failed} item(ns) com problema.` : "\nTudo certo.");
process.exit(failed ? 1 : 0);
