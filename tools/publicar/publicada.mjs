// What a published copy has and the ones in the repository do not: where the versions are and whose they have to be.
// It is given to `tauri build --config`. The build only signs where the private key is: without it the installer comes
// out unsigned, and it is signed afterwards wherever the key is kept.

export function published(repo, pubkey, signs = true) {
  if (!/^[\w.-]+\/[\w.-]+$/.test(repo ?? "")) throw new Error(`No se sabe dónde se publica: «${repo}»`);
  if (!pubkey?.trim()) throw new Error("Falta la clave pública con la que se comprueba que una versión es de Forge.");
  return {
    bundle: { createUpdaterArtifacts: signs },
    plugins: {
      updater: {
        pubkey: pubkey.trim(),
        endpoints: [`https://github.com/${repo}/releases/latest/download/latest.json`],
        windows: { installMode: "passive" },
      },
    },
  };
}

if (process.argv[1]?.endsWith("publicada.mjs")) {
  console.log(JSON.stringify(published(process.env.GITHUB_REPOSITORY, process.env.FORGE_CLAVE_PUBLICA, !!process.env.TAURI_SIGNING_PRIVATE_KEY), null, 2));
}
