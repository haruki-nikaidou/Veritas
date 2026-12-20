{
  lib,
  stdenv,
  stdenvNoCC,
  bun,
  fetchurl,
  makeBinaryWrapper,
  writableTmpDirAsHomeHook,
  zstd,
}:

let
  version = (lib.importJSON ../package.json).version;

  manifests = lib.fileset.unions [
    ../package.json
    ../bun.lock
    (lib.fileset.fileFilter (file: file.name == "package.json") ../typescript)
  ];

  # Every package the lockfile names, for every platform, so the hash is the
  # same on each system. The offline install below picks this system's.
  bunDeps = stdenvNoCC.mkDerivation {
    pname = "veritas-dashboard-bun-deps";
    inherit version;

    src = lib.fileset.toSource {
      root = ../.;
      fileset = manifests;
    };

    nativeBuildInputs = [
      bun
      writableTmpDirAsHomeHook
      zstd
    ];

    dontConfigure = true;

    buildPhase = ''
      runHook preBuild

      export BUN_INSTALL_CACHE_DIR=$(mktemp -d)/bun-cache
      bun pm fetch --os='*' --cpu='*' --libc='*'
      find "$BUN_INSTALL_CACHE_DIR" -mindepth 2 -maxdepth 3 -type l -delete
      find "$BUN_INSTALL_CACHE_DIR" -mindepth 1 -maxdepth 2 -type d -empty -delete

      mkdir -p $out
      LC_ALL=C tar \
        --sort=name \
        --mtime="@$SOURCE_DATE_EPOCH" \
        --owner=0 --group=0 --numeric-owner \
        --pax-option=exthdr.name=%d/PaxHeaders/%f,delete=atime,delete=ctime \
        --zstd -cf $out/bun-cache.tar.zst \
        -C "$BUN_INSTALL_CACHE_DIR" .

      runHook postBuild
    '';

    dontInstall = true;
    dontFixup = true;

    outputHashMode = "recursive";
    outputHash = "sha256-O7Y3YwAOXzUydMsBYBlSYhtTSgS+MBWtu6Gp0xbgSUk=";
  };

  # project.inlang/settings.json loads inlang's plugins from jsDelivr, which
  # the sandbox cannot reach. Without them paraglide compiles no message and
  # the build still succeeds, so a missing one must fail evaluation here.
  # inlang falls back to its cache, which is seeded with what each version
  # range resolves to.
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
  inlangModules = (lib.importJSON ../typescript/dashboard/project.inlang/settings.json).modules;
  # The cache file name, as @inlang/sdk's plugin/cache.js derives it: the
  # 64-bit FNV-1a hash of the URL, in base 36.
  inlangCacheName = ''
    const url = new TextEncoder().encode(process.argv[1]);
    const hash = url.reduce((h, b) => BigInt.asUintN(64, (h ^ BigInt(b)) * 1099511628211n), 14695981039346656037n);
    console.log(hash.toString(36));
  '';
in
stdenvNoCC.mkDerivation {
  pname = "veritas-dashboard";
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
    assert lib.assertMsg (
      lib.sort lib.lessThan inlangModules == lib.attrNames inlangPlugins
    ) "nix/dashboard.nix: inlangPlugins must match the modules of project.inlang/settings.json";
    ''
      runHook preConfigure

      export BUN_INSTALL_CACHE_DIR=$(mktemp -d)
      tar --zstd --no-same-owner -xf ${bunDeps}/bun-cache.tar.zst -C "$BUN_INSTALL_CACHE_DIR"
      # The only install scripts are grpc-tools' protoc download and
      # protobufjs' version check; the generated code is committed.
      bun install --offline --frozen-lockfile --ignore-scripts

      cache=typescript/dashboard/project.inlang/cache/plugins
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
    # enhanced-img's sharp loads a prebuilt libvips linked to libstdc++.
    cd typescript/dashboard
    LD_LIBRARY_PATH=${lib.makeLibraryPath [ stdenv.cc.cc ]} \
      bun --bun node_modules/.bin/vite build

    runHook postBuild
  '';

  # The build bundles every dependency, so `build/` is the whole app.
  installPhase = ''
    runHook preInstall

    mkdir -p $out/share
    cp -r build $out/share/veritas-dashboard
    makeWrapper ${lib.getExe bun} $out/bin/veritas-dashboard \
      --add-flags $out/share/veritas-dashboard/index.js

    runHook postInstall
  '';

  passthru = { inherit bunDeps; };

  meta = {
    description = "Veritas dashboard: the SvelteKit web app on Bun";
    homepage = "https://github.com/haruki-nikaidou/Veritas";
    license = lib.licenses.mit;
    platforms = bun.meta.platforms;
    mainProgram = "veritas-dashboard";
  };
}
