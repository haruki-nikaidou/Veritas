{
  lib,
  makeRustPlatform,
  rustToolchain,
  protobuf,
  pkg-config,
  makeWrapper,
  aws-lc,
  zstd,
  ffmpeg-full,
  mkvtoolnix-cli,
  bubblewrap,
}:

let
  rustPlatform = makeRustPlatform {
    cargo = rustToolchain;
    rustc = rustToolchain;
  };
  workspace = (lib.importTOML ../Cargo.toml).workspace.package;
in
rustPlatform.buildRustPackage {
  pname = "veritas-ai-background-task-runner";
  inherit (workspace) version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../bin
      ../lib
      ../modules
      ../proto
      # Cargo loads every member of the workspace, and manage-tool embeds
      # these.
      ../migrations
      ../.sqlx
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  cargoBuildFlags = [
    "--package"
    "ai-background-task-runner"
  ];

  nativeBuildInputs = [
    protobuf
    pkg-config
    makeWrapper
  ];
  # nixpkgs makes the -sys crates link the system libraries instead of
  # building their bundled copies.
  buildInputs = [
    aws-lc
    zstd
  ];

  env = {
    SQLX_OFFLINE = "true";
    PROTOC = lib.getExe protobuf;
  };

  # The tools a task runs, and the sandbox it runs them in.
  postFixup = ''
    wrapProgram $out/bin/ai-background-task-runner \
      --prefix PATH : ${
        lib.makeBinPath [
          ffmpeg-full
          mkvtoolnix-cli
          bubblewrap
        ]
      }
  '';

  # The tests need PostgreSQL, Redis and Iggy (docs/build-and-test.md).
  doCheck = false;

  meta = {
    description = "Veritas background task runner: runs the home agent's tool tasks in a sandbox";
    homepage = "https://github.com/haruki-nikaidou/Veritas";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "ai-background-task-runner";
  };
}
