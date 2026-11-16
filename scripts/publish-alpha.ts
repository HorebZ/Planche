import { strict as assert } from "node:assert";
import { mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { run } from "./release-alpha";
import { type Manifest, mergeManifests, validateVersion } from "./release-manifest";

const repo = "HorebZ/Planche";
const root = resolve(import.meta.dir, "..");

function gh(args: string[]) {
  const result = Bun.spawnSync(["gh", ...args, "--repo", repo], { cwd: root });
  assert(result.exitCode === 0, result.stderr.toString());
  return result.stdout.toString();
}

function release(tag: string): { draft: boolean; assets: { name: string }[] } | undefined {
  const result = Bun.spawnSync(["gh", "api", `repos/${repo}/releases/tags/${tag}`]);
  if (result.exitCode !== 0 && result.stderr.toString().includes("HTTP 404")) {
    const drafts = Bun.spawnSync(["gh", "api", `repos/${repo}/releases?per_page=100`]);
    assert(drafts.exitCode === 0, drafts.stderr.toString());
    return JSON.parse(drafts.stdout.toString()).find(
      (entry: { tag_name: string; draft: boolean }) => entry.draft && entry.tag_name === tag,
    );
  }
  assert(result.exitCode === 0, result.stderr.toString());
  return JSON.parse(result.stdout.toString());
}

async function publish() {
  const config = JSON.parse(await readFile(join(root, "app/src-tauri/tauri.conf.json"), "utf8"));
  const version: string = config.version;
  validateVersion(version);
  const status = Bun.spawnSync(["git", "status", "--porcelain"], { cwd: root });
  assert(
    status.exitCode === 0 && !status.stdout.toString().trim(),
    "Commit the release code before publishing",
  );
  const commitResult = Bun.spawnSync(["git", "rev-parse", "HEAD"], { cwd: root });
  assert(commitResult.exitCode === 0, "Cannot determine release commit");
  const commit = commitResult.stdout.toString().trim();
  const directory = resolve(
    process.argv[2] ||
      join(root, "target/release", process.platform === "linux" ? "linux" : "alpha", version),
  );
  const build = JSON.parse(await readFile(join(directory, "build.json"), "utf8"));
  assert(
    build.version === version && build.commit === commit && !build.dirty,
    "Rebuild this version from the clean release commit before publishing",
  );
  const incoming: Manifest = {
    ...JSON.parse(await readFile(join(directory, "latest.json"), "utf8")),
    commit,
  };
  assert(incoming.version === version, "Build this version before publishing");
  mergeManifests(undefined, incoming);
  const files = (await readdir(directory)).filter((name) =>
    /\.(dmg|app\.tar\.gz(?:\.sig)?|AppImage(?:\.sig)?)$/.test(name),
  );
  for (const [platform, asset] of Object.entries(incoming.platforms)) {
    const filename = basename(new URL(asset.url).pathname);
    assert(
      files.includes(filename) && files.includes(`${filename}.sig`),
      `Missing signed package ${filename}`,
    );
    assert(
      (await readFile(join(directory, `${filename}.sig`), "utf8")).trim() === asset.signature,
      `Signature mismatch for ${filename}`,
    );
    if (platform.startsWith("darwin-")) {
      const installer = filename.replace(/\.app\.tar\.gz$/, ".dmg");
      assert(files.includes(installer), `Missing macOS installer ${installer}`);
    }
  }
  run(["bun", "run", "check"]);

  const tag = `v${version}`;
  const reference = Bun.spawnSync(["gh", "api", `repos/${repo}/git/ref/tags/${tag}`]);
  if (reference.exitCode !== 0 && reference.stderr.toString().includes("HTTP 404")) {
    run([
      "gh",
      "api",
      "--method",
      "POST",
      `repos/${repo}/git/refs`,
      "-f",
      `ref=refs/tags/${tag}`,
      "-f",
      `sha=${commit}`,
    ]);
  } else {
    assert(reference.exitCode === 0, reference.stderr.toString());
    const remoteCommit = Bun.spawnSync([
      "gh",
      "api",
      `repos/${repo}/commits/${tag}`,
      "--jq",
      ".sha",
    ]);
    assert(
      remoteCommit.exitCode === 0 && remoteCommit.stdout.toString().trim() === commit,
      "The release tag points to a different commit",
    );
  }
  let current = release(tag);
  if (!current) {
    gh([
      "release",
      "create",
      tag,
      "--draft",
      "--target",
      commit,
      ...(version.includes("-alpha.") ? ["--prerelease"] : []),
      "--title",
      `Planche ${version}`,
      "--notes",
      incoming.notes,
    ]);
    current = release(tag);
  }
  const temporary = await mkdtemp(join(tmpdir(), "planche-release-"));
  try {
    for (const filename of files) {
      if (current?.assets.some((asset) => asset.name === filename)) {
        gh(["release", "download", tag, "--pattern", filename, "--dir", temporary, "--clobber"]);
        assert(
          (await readFile(join(directory, filename))).equals(
            await readFile(join(temporary, filename)),
          ),
          `Published ${filename} differs; use a new version`,
        );
      } else {
        gh(["release", "upload", tag, join(directory, filename)]);
      }
    }
    const readManifest = async (releaseTag: string) => {
      if (!release(releaseTag)?.assets.some((asset) => asset.name === "latest.json")) {
        return undefined;
      }
      gh([
        "release",
        "download",
        releaseTag,
        "--pattern",
        "latest.json",
        "--dir",
        temporary,
        "--clobber",
      ]);
      return JSON.parse(await readFile(join(temporary, "latest.json"), "utf8")) as Manifest;
    };
    const combined = mergeManifests(await readManifest(tag), incoming);
    const manifestPath = join(temporary, "latest.json");
    await writeFile(manifestPath, `${JSON.stringify(combined, null, 2)}\n`);
    gh(["release", "upload", tag, manifestPath, "--clobber"]);
    if (current?.draft) {
      gh(["release", "edit", tag, "--draft=false"]);
    }

    const feed = version.includes("-alpha.") ? "alpha" : "stable";
    if (!release(feed)) {
      gh([
        "release",
        "create",
        feed,
        "--target",
        commit,
        "--prerelease",
        "--title",
        `Planche ${feed} update feed`,
        "--notes",
        "Update metadata. Download installers from the versioned releases.",
      ]);
    }
    const previous = await readManifest(feed);
    if (previous && Bun.semver.order(previous.version, version) > 0) {
      console.log("Packages published; a newer update feed was preserved.");
      return;
    }
    await writeFile(
      manifestPath,
      `${JSON.stringify(mergeManifests(previous, combined), null, 2)}\n`,
    );
    gh(["release", "upload", feed, manifestPath, "--clobber"]);
  } finally {
    await rm(temporary, { recursive: true, force: true });
  }
}

if (import.meta.main) {
  await publish();
}
