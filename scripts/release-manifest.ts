/**
 * What a release needs besides its packages, written next to them:
 *
 * - latest.json, which an installed Laufzeit reads to update itself
 *   (src-tauri/src/commands/updates.rs): the version and each package's URL and signature, in the
 *   format of Tauri's updater;
 * - SHA256SUMS, for people who download by hand.
 *
 * Every package that updates itself needs its .sig from `tauri signer sign --app-version` first.
 * Each one is checked against the public key built into Laufzeit: a release signed with another
 * key would install nowhere. The .sig files are removed, their content is in latest.json.
 *
 * Run: bun scripts/release-manifest.ts <folder with the packages> <version>
 */
import { createHash, createPublicKey, verify } from "node:crypto";
import { readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [folder, version, source = join(import.meta.dir, "../src-tauri/src/commands/updates.rs")] = process.argv.slice(2);
if (!folder || !version) throw new Error("usage: bun scripts/release-manifest.ts <folder> <version>");

const KINDS = { appimage: ".AppImage", deb: ".deb", rpm: ".rpm" };
const DOWNLOADS = `https://github.com/firsttris/laufzeit/releases/download/v${version}`;

const decode = (text: string) => Buffer.from(text, "base64");
/** The lines of a minisign file, which Tauri wraps in base64 once more. */
const lines = (encoded: string) => decode(encoded.trim()).toString().split("\n");

// A minisign key or signature: 2 bytes algorithm, 8 bytes key id, then the ed25519 part.
const builtIn = readFileSync(source, "utf8").match(/PUBLIC_KEY: &str\s*=\s*"([^"]+)"/)?.[1];
if (!builtIn) throw new Error(`no PUBLIC_KEY in ${source}`);
const publicKey = decode(lines(builtIn)[1]);
// What node wants in front of a bare ed25519 key.
const DER_PREFIX = Buffer.from("302a300506032b6570032100", "hex");
const key = createPublicKey({ key: Buffer.concat([DER_PREFIX, publicKey.subarray(10)]), format: "der", type: "spki" });

function checkSignature(name: string, content: Buffer, encoded: string) {
  const [, signatureLine, comment, globalLine] = lines(encoded);
  const signature = decode(signatureLine);
  if (!signature.subarray(2, 10).equals(publicKey.subarray(2, 10))) {
    throw new Error(`${name} is signed with another key than the one built into Laufzeit (TAURI_SIGNING_PRIVATE_KEY)`);
  }
  const trusted = comment.replace(/^trusted comment: /, "");
  const ok =
    verify(null, createHash("blake2b512").update(content).digest(), key, signature.subarray(10)) &&
    verify(null, Buffer.concat([signature.subarray(10), Buffer.from(trusted)]), key, decode(globalLine));
  if (!ok) throw new Error(`the signature of ${name} is wrong`);
  if (!trusted.split("\t").includes(`version:${version}`)) throw new Error(`${name} isn't signed as version ${version}`);
}

const names = readdirSync(folder).sort();
const platforms: Record<string, { url: string; signature: string }> = {};
for (const [kind, extension] of Object.entries(KINDS)) {
  const packages = names.filter((name) => name.endsWith(extension));
  if (packages.length !== 1) throw new Error(`expected one ${extension} in ${folder}, found ${packages.length}`);
  const [name] = packages;
  const signature = readFileSync(join(folder, `${name}.sig`), "utf8").trim();
  checkSignature(name, readFileSync(join(folder, name)), signature);
  platforms[`linux-x86_64-${kind}`] = { url: `${DOWNLOADS}/${name}`, signature };
}

const manifest = { version, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(folder, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);

for (const name of names.filter((n) => n.endsWith(".sig"))) rmSync(join(folder, name));
const sums = readdirSync(folder)
  .filter((name) => name !== "SHA256SUMS")
  .sort()
  .map(
    (name) =>
      `${createHash("sha256")
        .update(readFileSync(join(folder, name)))
        .digest("hex")}  ${name}\n`,
  );
writeFileSync(join(folder, "SHA256SUMS"), sums.join(""));
console.log(sums.join(""));
