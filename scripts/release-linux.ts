import { strict as assert } from "node:assert";
import { chmod, copyFile, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { run } from "./release-alpha";
import { type Manifest, validateVersion } from "./release-manifest";

export function linuxManifest(version: string, signature: string): Manifest {
  validateVersion(version);
  assert(signature.trim(), "Missing AppImage signature");

  return {
    version,
    notes:
      "Linux preview: run the x86_64 AppImage on Ubuntu/Kubuntu 24.04 or Arch Linux. Enable KWallet or GNOME Keyring Secret Service. Native desktop validation is ongoing.",
    pub_date: new Date().toISOString(),
    platforms: {
      "linux-x86_64-appimage": {
        url: `https://github.com/HorebZ/Planche/releases/download/v${version}/Planche_${version}_x86_64.AppImage`,
        signature: signature.trim(),
      },
    },
  };
}

async function build() {
  const mode = process.argv[2];
  assert(!mode || mode === "--unsigned" || mode === "--sign-only", "Use --unsigned or --sign-only");
  const root = resolve(import.meta.dir, "..");
  const config = JSON.parse(await readFile(join(root, "app/src-tauri/tauri.conf.json"), "utf8"));
  const version: string = config.version;
  validateVersion(version);
  const output = join(root, "target/release/linux", version);
  const filename = `Planche_${version}_x86_64.AppImage`;
  const path = join(output, filename);
  const env = {
    ...process.env,
    PLANCHE_TOKEN: undefined,
    PLANCHE_GITHUB_CLIENT_SECRET: undefined,
    VITE_MOCK: undefined,
  };
  const buildEnv = {
    ...env,
    TAURI_SIGNING_PRIVATE_KEY: undefined,
    TAURI_SIGNING_PRIVATE_KEY_PATH: undefined,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: undefined,
  };

  if (mode !== "--sign-only") {
    assert(
      process.platform === "linux" && process.arch === "x64",
      "Build Linux releases on Linux x86_64",
    );
    assert(
      process.env.PLANCHE_GITHUB_CLIENT_ID?.trim(),
      "Set the public PLANCHE_GITHUB_CLIENT_ID before building",
    );
    for (const path of ["Cargo.toml", "app/src-tauri/Cargo.toml"]) {
      const cargo = await readFile(join(root, path), "utf8");
      assert(
        cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1] === version,
        `Version mismatch in ${path}`,
      );
    }
    const pkg = JSON.parse(await readFile(join(root, "app/package.json"), "utf8"));
    assert(pkg.version === version, "Version mismatch in app/package.json");
    const cli = JSON.parse(
      await readFile(join(root, "app/node_modules/@tauri-apps/cli/package.json"), "utf8"),
    );
    assert(
      Bun.semver.satisfies(cli.version, ">=2.12.0 <3.0.0"),
      "Tauri CLI 2.12+ is required for native Wayland AppImages",
    );

    run(["bun", "run", "check"], buildEnv);
    run(["bun", "run", "--cwd", "app", "tauri", "build", "--bundles", "appimage"], buildEnv);
    await mkdir(output, { recursive: true });

    const directory = join(root, "target/release/bundle/appimage");
    const built = (await readdir(directory)).filter(
      (name) => name.includes(version) && name.endsWith(".AppImage"),
    );
    assert(built.length === 1, `Expected exactly one AppImage for ${version}`);
    await copyFile(join(directory, built[0]), path);
    await chmod(path, 0o755);
    const commit = Bun.spawnSync(["git", "rev-parse", "HEAD"], { cwd: root });
    const status = Bun.spawnSync(["git", "status", "--porcelain"], { cwd: root });
    assert(commit.exitCode === 0 && status.exitCode === 0, "Cannot determine source provenance");
    await writeFile(
      join(output, "build.json"),
      `${JSON.stringify({ version, commit: commit.stdout.toString().trim(), dirty: status.stdout.toString().trim() !== "", arch: "x86_64", os: "linux" }, null, 2)}\n`,
    );
  }

  if (mode === "--unsigned") {
    console.log(`Unsigned AppImage ready: ${output}`);
    return;
  }

  const key = process.env.TAURI_SIGNING_PRIVATE_KEY_PATH || join(root, ".local/release/alpha.key");
  assert(
    process.env.TAURI_SIGNING_PRIVATE_KEY || (await Bun.file(key).exists()),
    "Restore the original updater signing key before signing",
  );
  const signer = [
    join(root, "app/node_modules/.bin/tauri"),
    "signer",
    "sign",
    "--app-version",
    version,
  ];
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY) {
    signer.push("--private-key-path", key);
  }
  run([...signer, path], {
    ...env,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "",
  });
  const signature = await readFile(`${path}.sig`, "utf8");
  if (process.platform === "linux") {
    run(
      [
        "cargo",
        "test",
        "-p",
        "planche-core",
        "built_release_has_valid_signature_and_expected_package",
        "--",
        "--ignored",
      ],
      { ...buildEnv, PLANCHE_RELEASE_ARCHIVE: path, PLANCHE_RELEASE_VERSION: version },
    );
  }

  await writeFile(
    join(output, "latest.json"),
    `${JSON.stringify(linuxManifest(version, signature), null, 2)}\n`,
  );
  console.log(`Signed Linux AppImage ready: ${output}`);
}

if (import.meta.main) {
  await build();
}
