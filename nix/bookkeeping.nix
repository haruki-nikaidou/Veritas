{
  lib,
  stdenvNoCC,
  bun,
  fetchurl,
  makeBinaryWrapper,
  writableTmpDirAsHomeHook,
  zstd,
  # The Bun workspace's packages, fetched once for every web app: the
  # dashboard's `bunDeps` (nix/dashboard.nix).
  bunDeps,
}:

let
  version = (lib.importJSON ../package.json).version;

  manifests = lib.fileset.unions [
    ../package.json
    ../bun.lock
    (lib.fileset.fileFilter (file: file.name == "package.json") ../typescript)
  ];

  # As in nix/dashboard.nix: inlang's plugins, which the sandbox cannot
  # fetch from jsDelivr, seeded into its cache.
  inlangPlugins = {
    "https://cdn.jsdelivr.net/npm/@inlang/plugin-message-format@4/dist/index.js" = fetchurl {
      url = "https://cdn.jsdelivr.net/npm/@inlang/plugin-message-format@4.6.4/dist/index.js";
      hash = "sha256-4HWYlGjFzgggrAAwBEpkWjyXmYc0ixZXuK9tcWtq1wQ=";
    };
    "https://cdn.jsdelivr.net/npm/@inlang/plugin-m-function-matcher@2/dist/index.js" = fetchurl {
      url = "https://cdn.jsdelivr.net/npm/@inlang/plugin-m-function-matcher@2.4.6/dist/index.js";
      hash = "sha256-DBW+f48mfmRbyC0vgc0Dce+r0pCMtaBBQNpjRfBqLWU=";
    };
  };
  inlangModules =
    (lib.importJSON ../typescript/bookkeeping/project.inlang/settings.json).modules;
  # The cache file name, as @inlang/sdk's plugin/cache.js derives it: the
  # 64-bit FNV-1a hash of the URL, in base 36.
  inlangCacheName = ''
    const url = new TextEncoder().encode(process.argv[1]);
    const hash = url.reduce((h, b) => BigInt.asUintN(64, (h ^ BigInt(b)) * 1099511628211n), 14695981039346656037n);
    console.log(hash.toString(36));
  '';
in
stdenvNoCC.mkDerivation {
  pname = "veritas-bookkeeping";
  inherit version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      manifests
      ../typescript
    ];
  };

  nativeBuildInputs = [
    bun
    makeBinaryWrapper
    writableTmpDirAsHomeHook
    zstd
  ];

  configurePhase =
    assert lib.assertMsg (lib.sort lib.lessThan inlangModules == lib.attrNames inlangPlugins)
      "nix/bookkeeping.nix: inlangPlugins must match the modules of project.inlang/settings.json";
    ''
      runHook preConfigure

      export BUN_INSTALL_CACHE_DIR=$(mktemp -d)
      tar --zstd --no-same-owner -xf ${bunDeps}/bun-cache.tar.zst -C "$BUN_INSTALL_CACHE_DIR"
      # The only install scripts are grpc-tools' protoc download and
      # protobufjs' version check; the generated code is committed.
      bun install --offline --frozen-lockfile --ignore-scripts

      cache=typescript/bookkeeping/project.inlang/cache/plugins
      mkdir -p $cache
      ${lib.concatMapAttrsStringSep "\n" (url: file: ''
        cp ${file} $cache/$(bun -e ${lib.escapeShellArg inlangCacheName} ${lib.escapeShellArg url})
      '') inlangPlugins}

      runHook postConfigure
    '';

  buildPhase = ''
    runHook preBuild

    # `bun run build` would exec vite's `#!/usr/bin/env node`, which the
    # sandbox lacks; run it under Bun, the runtime production uses.
    cd typescript/bookkeeping
    bun --bun node_modules/.bin/vite build

    runHook postBuild
  '';

  # The build bundles every dependency, so `build/` is the whole app.
  installPhase = ''
    runHook preInstall

    mkdir -p $out/share
    cp -r build $out/share/veritas-bookkeeping
    makeWrapper ${lib.getExe bun} $out/bin/veritas-bookkeeping \
      --add-flags $out/share/veritas-bookkeeping/index.js

    runHook postInstall
  '';

  meta = {
    description = "Veritas Bookkeeping: the SvelteKit web app on Bun";
    homepage = "https://github.com/haruki-nikaidou/Veritas";
    license = lib.licenses.mit;
    platforms = bun.meta.platforms;
    mainProgram = "veritas-bookkeeping";
  };
}
