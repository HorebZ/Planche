import { strict as assert } from "node:assert";

export type Manifest = {
  version: string;
  notes: string;
  pub_date: string;
  commit?: string;
  platforms: Record<string, { url: string; signature: string }>;
};

export function validateVersion(version: string) {
  assert(/^\d+\.\d+\.\d+(?:-alpha\.\d+)?$/.test(version), "Use a stable or alpha version");
}

export function mergeManifests(existing: Manifest | undefined, incoming: Manifest): Manifest {
  validateVersion(incoming.version);
  assert(Object.keys(incoming.platforms).length > 0, "Missing release platforms");
  for (const asset of Object.values(incoming.platforms)) {
    assert(
      asset.signature.trim() &&
        asset.url.startsWith(
          `https://github.com/HorebZ/Planche/releases/download/v${incoming.version}/`,
        ),
      "Invalid signed release asset",
    );
  }
  if (!existing || existing.version !== incoming.version) {
    assert(
      !existing || Bun.semver.order(existing.version, incoming.version) < 0,
      "Refusing to downgrade the update feed",
    );
    return incoming;
  }

  assert(
    !existing.commit || existing.commit === incoming.commit,
    "Platforms must be built from the same commit",
  );
  for (const [target, asset] of Object.entries(incoming.platforms)) {
    const previous: Manifest["platforms"][string] | undefined = existing.platforms[target];
    assert(
      !previous || (previous.url === asset.url && previous.signature === asset.signature),
      `Refusing to replace published ${target} artifacts`,
    );
  }

  return {
    ...incoming,
    notes: existing.notes || incoming.notes,
    pub_date: existing.pub_date,
    platforms: { ...existing.platforms, ...incoming.platforms },
  };
}
