# Phase 0 / M2-G — Godot 接続と化学式ラボ

実装・検証日: 2026-10-27。`chemifacta-core` を変更せず、Godot/GDScript と接続する最小の縦切りを作成した。化学式ラボは開発用の計算・データ閲覧画面であり、ゲーム内の未知試料を分析前に同定する機能ではない。採用済みの設計・配色・技術方針の変更なし。

## 固定バージョンと構成

| 項目 | 使用版・条件 |
| --- | --- |
| Godot 標準版 | **4.7.2-stable**, official `ed1daf0bf`。2026-10-27 時点の公式最新安定版 |
| gdext / `godot` crate | **0.5.5** を完全一致指定、`api-4-7`。既定の全API生成を無効にし、必要な RefCounted 等のみ生成 |
| Rust / Cargo | 検証環境 stable **1.99.1**、edition 2024。gdext 0.5.5 の MSRV は **1.94** |
| OS・CPU | Ubuntu 24.04 / WSL2、Linux x86_64 |
| 描画 | Compatibility / OpenGL。撮影は WSLg + Mesa llvmpipe（ソフトウェア描画） |
| UI | 1280×720 以上、Noto Sans JP / JetBrains Mono、OFL 1.1 |

出典: [Godot リリース](https://github.com/godotengine/godot/releases/tag/4.7.2-stable)、[gdext リリース](https://github.com/godot-rust/gdext/releases/tag/v0.5.5)、[gdext Rust 要件](https://github.com/godot-rust/gdext/blob/v0.5.5/Cargo.toml)、[API features](https://github.com/godot-rust/gdext/blob/v0.5.5/godot/Cargo.toml)。

```text
crates/chemifacta-godot/       cdylib。ChemCore の登録と値・単位・エラーの変換
game/project.godot           Compatibility renderer、最小1280×720
game/chemifacta.gdextension   Linux x86_64/arm64、Windows x86_64 のdebug/releaseパス
game/scenes/formula_lab.tscn 初期画面
game/scripts/               表示・入力制御、化学式の下付き／上付き化
game/themes/instrument.tres  共通 Theme リソース
game/assets/fonts/          フォント本体とGodotのimport設定
game/tests/                 ヘッドレス統合テスト、実描画PNG撮影
game/bin/                   ビルド後の拡張配置先（無視対象）
tools/                      取得・ビルド・テスト・起動・撮影用bash
assets/LICENSES.md           素材出典、SHA-256、利用条件とライセンス全文への案内
```

Godot のキャッシュ `game/.godot/`、`game/bin/`、ルート `target/`・`.tools/`・`dist/` は `.gitignore` 対象。Godot 本体・ダウンロード ZIP はユーザー領域にのみ置く。アプリの再現可能な依存解決のため `Cargo.lock` は追跡対象とする（M1 文書の「lock を無視」は当時の記録で、現状の `.gitignore` にその設定はない）。

## Linux / WSL での再現手順

必要なもの: bash、curl、Python 3、GNU coreutils（timeout 等）、ripgrep、Rust とネイティブリンカー。Rust は [rustup 公式](https://rustup.rs/) の stable + rustfmt + clippy を用意する。スクリプトは PATH の cargo、なければ `$HOME/.cargo/bin/cargo` を使い、シェル初期化ファイルを変更しない。sudo は使わない。

```sh
# リポジトリのルートで実行。取得 -> Rustビルド -> import -> GDScript検証。
./tools/test-godot.sh

# 個別操作
./tools/get-godot.sh
./tools/build-godot.sh
./tools/build-godot.sh --release
./tools/import-godot.sh
./tools/run-godot.sh
./tools/run-godot.sh --editor
./tools/capture-godot.sh

# 受入チェック
cargo build -p chemifacta-godot
cargo clippy -p chemifacta-godot -- -D warnings
cargo fmt --check
```

Rust が PATH にないシェルでは `cargo` を `~/.cargo/bin/cargo` に置き換える。単独の `cargo build` は `target/` にだけ出力するため、Godot 起動前には `build-godot.sh` で `game/bin/` へ配置する。`build-godot.sh` は `--locked` を指定し、出力先をルート `target/` に固定する。

Godot は公式 GitHub release から取得し、公式 `SHA512-SUMS.txt` に掲載された Linux x86_64 / arm64 のハッシュをスクリプトに固定して照合する。ZIP からは想定する実行ファイルだけを抽出し、一時アーカイブを削除する。HTTPS と固定ハッシュによる破損・意図しない差し替え検出であり、独立した署名検証を実装したものではない。既存の取得済みバイナリは版を確認して再利用する。

- 既定: `${XDG_DATA_HOME:-$HOME/.local/share}/chemifacta/godot/4.7.2/`
- `CHEMIFACTA_GODOT_DIR=/path` で保存先の親を変更できる。リポジトリ内なら `.tools/godot` 等の無視対象にする。
- `GODOT_BIN=/absolute/path/to/godot` で既存 **4.7.2 stable** を使用できる。
- 同じ `game/` に対する editor/import を複数同時に起動しない。検証中の並行 import ではエンジンの signal 11 を観測した。
- Godot 4.7.2 / gdext 0.5.5 は、初回スキャンで拡張を動的発見した後の終了時にクラッシュする既報があり、本環境のLinuxでもキャッシュなしimportで再現した。[gdext issue #1711](https://github.com/godot-rust/gdext/issues/1711)。`import-godot.sh` は `.godot/extension_list.cfg` に拡張を先に記録し、起動時ロードにする回避策を実装する。`test` / `run` / `capture` は全てこの経路を使う。エラーを無視した再試行ではない。
- `.godot/` を持たない新規checkoutでは、ビルド後に `import-godot.sh` が必要。プロジェクト全体の custom theme を起動前に指定せず、シーン側へ Theme を設定して初回フォント import との循環を避けている。

## Godot 公開 API

GDScript 例:

```gdscript
var core = ClassDB.instantiate("ChemCore")  # RefCounted
var result: Dictionary = core.parse_formula("H2O")
if result.ok:
    print(result.composition)          # { "H": 2, "O": 1 }
    print(result.charge)               # 0
    print(result.molar_mass_g_mol)     # 18.015
else:
    print(result.error.message)
var catalog: Dictionary = core.list_elements()
```

`parse_formula(input)`:

| フィールド | 内容 |
| --- | --- |
| `ok`, `input`, `formula` | 成否、元入力、Rustでtrim済みの入力 |
| `composition` | 記号→整数個数。Rust BTreeMap の安定した順序を維持 |
| `charge` | 符号付き整数の電荷数 z。C 単位の電荷量ではない |
| `molar_mass_g_mol`, `molar_mass_unit` | core の kg/mol を g/mol へ変換、単位文字列は `g/mol` |
| `molar_mass_error` | 質量計算不能の理由。正常時 null |
| `source` | 中核元素表の出典URL |
| `error` | `kind`, `message`, `position_byte`, `position_char` |

パース成功でも標準原子量未定義（例 `Tc`）なら `ok=true`、組成・電荷は返し、モル質量は **null** と理由を返す。ゼロや同位体の質量数を代入しない。パース失敗時は組成・電荷・質量を返さない。データ読込み失敗も `ok=false` で返し、位置は null。`unwrap` 等でクラッシュさせない。

エラー位置は **元入力を基準とする0始まり**。core のtrim済みUTF-8バイト位置を、先頭空白を含む元入力のバイト位置と Godot の文字位置へ変換する。UI は「文字 n」を1始まりで表示し、Enter／計算ボタン時には該当文字を選択する。水和物の中点のような複数バイト文字でも位置がずれない。

`list_elements()` は `ok`, `elements`, `dataset`, `source`, `accessed`, `license_note`。各行は `atomic_number`, `symbol`, `name`（原表の英名）, `atomic_weight`, `uncertainty`, `classification`, `source`, `notes`。原子番号順に118元素、未定義値は null。相対原子量は無次元で、表の不確かさを一律の統計誤差と解釈しない。

API の計算内容・文法・科学的な近似は [M1](../core/M1.md) をそのまま使う。中核APIの不足はなかった。GDScript は下付き・上付きへの表示変換だけを行い、元素組成やモル質量を再計算しない。

## 画面とテーマ

[ui-direction.md](../design/ui-direction.md) の全11色、4px基準、パネル余白12px、内部間隔8px・区画間16px、角丸4px、2pxフォーカス枠を Theme に実装。本文14px・注記12px・小見出し16px・パネル20px・画面24px。数値・入力・化学式には JetBrains Mono、日本語には Noto Sans JP を使う。可変フォントは OpenType `wght` タグの数値キーで400を指定し、TextServer が400を受け取ることも検証する。

- 左: 記号・英名・番号検索ができる元素一覧。記号ボタンで入力へ追加。
- 中央: ASCII入力、例、入力診断、28px行の元素組成表。
- 右: 下付き・上付き化学式、g/mol、電荷数、未定義・近似注記。
- 下: データの出典・取得日、簡略化・不確かさ未伝播・異星試料への適用限界。

色だけに依存しない `✓ / ! / △ / —` と説明文字を併用。長い式は右の表示を省略して入力・ツールチップで全文確認でき、長いエラー理由も表示行数を制限する。元素ライブラリは英名・原子量の2行リストであり、組成表の28px行と区別している。実験台や研究ノートは M5/M4 の対象で、M2-G の初期画面では代わりに計算入力と出典を配置した。

## 検証とスクリーンショット

最終実行の結果を以下に記録する（中核の並行変更は別担当）。

| 検証 | 結果 |
| --- | --- |
| `cargo build -p chemifacta-godot` | 成功 |
| `cargo clippy -p chemifacta-godot -- -D warnings` | 成功。途中で検出した中核の警告は担当側で解消後に再確認 |
| `cargo fmt --check` | 成功。中核の編集中差分解消後に再確認 |
| `./tools/test-godot.sh` | 終了0、`H2O molar mass = 18.015 g/mol` と `M2-G PASS` |
| 新規取得先 + `.godot/` なし | SHA-512照合・ビルド・初回import・統合テスト成功。初回クラッシュ回避策を適用 |
| `./tools/capture-godot.sh` | WSLg/llvmpipe で実描画PNGを4枚保存 |
| Web / Windows native | 調査のみ。ビルド・実機ロード未実行 |

統合テストは拡張登録、kg→g変換、電荷、組成、水和物、異常式、原子量未定義、118元素の順序・出典、UTF-8/先頭空白の位置変換、化学式の表示、検索、シーン状態遷移・1280×720の境界・長い入力を確認する。`timeout` とエラーログ検出により、GDScriptエラー後にGodotが0を返すケースも成功扱いしない。化学モデルの保存則等は中核のテスト責務で、今回の adapter では重複実装していない。

PNG（Godot の Viewport を `Image.save_png` で保存）:

- [通常 / H₂O](screenshots/formula-lab-1280x720.png)
- [イオン / SO₄²⁻](screenshots/sulfate-1280x720.png)
- [入力位置エラー](screenshots/error-1280x720.png)
- [原子量未定義 / Tc](screenshots/undefined-1280x720.png)

撮影には GUI が必要で、headless には描画フレームバッファがない。音声は不要。WSLg 環境で音声ライブラリ不足とVSync非対応の警告が出たが、画面描画・PNG取得は成功した。

## Web（wasm）の調査結果・未検証手順

現行 gdext の Web は **実験的**。`wasm32-unknown-emscripten` を使い、`wasm32-unknown-unknown` は非対応。Rust nightly + rust-src + `-Zbuild-std` が必要。推奨 Emscripten は **3.1.74** で、gdext 0.5.5 CI も同版を使用する。CI の `EMSCRIPTEN_SRC_REF=4.0.13` は emsdk 自身の取得タグで、使用するコンパイラ版とは別。公式の nightly 日付固定は確認できず、実ビルドを通した日付を固定する作業が残る。[gdext Web guide](https://godot-rust.github.io/book/toolchain/export-web.html)、[v0.5.5 CI](https://github.com/godot-rust/gdext/blob/v0.5.5/.github/workflows/full-ci.yml)、[Rust target とABI条件](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-emscripten.html)。

0.5以降は通常のWebビルドに `api-custom` / LLVM / bindgen を要求しない。Web guide に残る旧記述より、[0.5 release notes](https://github.com/godot-rust/gdext/releases/tag/v0.5.0) と固定版featuresを優先する。

以下は **調査に基づく手順例で、未実行**。ツールチェーンはユーザー領域に置き、sudoやシェル設定変更を行わない。

```sh
rustup toolchain install nightly --component rust-src --target wasm32-unknown-emscripten
git clone https://github.com/emscripten-core/emsdk.git ~/.local/share/chemifacta/emsdk
cd ~/.local/share/chemifacta/emsdk
./emsdk install 3.1.74
./emsdk activate 3.1.74
source ./emsdk_env.sh
emcc --version
```

リポジトリルートへ戻り、**Web targetだけ**に次の rustflags を適用する。実装済みの設定ファイルではなく、今後 `.cargo/config.toml` に加える案:

```toml
[target.wasm32-unknown-emscripten]
rustflags = [
  "-Clink-arg=-sSIDE_MODULE=2",
  "-Cllvm-args=-enable-emscripten-cxx-exceptions=0",
  "-Zdefault-visibility=hidden",
  "-Zlink-native-libraries=no",
  "-Zemscripten-wasm-eh=false",
]
```

```sh
# 単一thread。API levelは本クレートのapi-4-7を使用する。
cargo +nightly build --locked -p chemifacta-godot --release \
  --target wasm32-unknown-emscripten -Zbuild-std \
  --features godot/experimental-wasm,godot/lazy-function-tables,godot/experimental-wasm-nothreads
```

`SIDE_MODULE=2` は動的ロード用、hidden は複数拡張のシンボル衝突対策。Rust 1.93以降の既定Wasm例外処理との不整合には `-Zemscripten-wasm-eh=false` を使う。thread版は nothreads feature を外し、共通flagsに `-Clink-arg=-pthread` と `-Ctarget-feature=+atomics` を追加する。`RUSTFLAGS` 環境変数は Cargo の設定を上書きするため、部分指定で共通flagsを落とさない。[Rust Wasm EH flag](https://doc.rust-lang.org/nightly/unstable-book/compiler-flags/emscripten-wasm-eh.html)、[Cargo flags の優先順位](https://doc.rust-lang.org/cargo/reference/config.html#buildrustflags)。

その後 `.wasm` を `game/bin/web/` に配置し、`.gdextension` に `web.debug.wasm32` / `web.release.wasm32`（thread版は `.threads.wasm32`）を追加する。現時点の `.gdextension` は **Web未ビルドのためこれらを登録していない**。Godot の同版 export templates を用意し、`variant/extensions_support=true`、`variant/thread_support` を拡張と揃える。本体と拡張のwasm名を重複させない。[Web export設定](https://docs.godotengine.org/en/stable/classes/class_editorexportplatformweb.html)。

Webの3Dも Compatibility / WebGL 2.0 を使う。thread版は HTTPS（localhost例外）と `Cross-Origin-Opener-Policy: same-origin`、`Cross-Origin-Embedder-Policy: require-corp` が必要。単一thread＋拡張時のヘッダー要否には公式本文と設定リファレンス間の不一致があるため、検証完了まではCOOP/COEP付きで確認し、「ヘッダーなし配信可能」と断定しない。[Godot Web export](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_web.html)。

エンジン本体のWebテンプレートを自作する場合は用途が異なり、公式要件は Emscripten **4.0.0+** / Python 3.9+ / SCons 4.4+、GDExtension対応に `dlink_enabled=yes`、単一threadは `threads=no`。これは拡張側推奨3.1.74と同じ条件ではないため、ABIと実動作の検証が必要。[Godot Web compilation](https://docs.godotengine.org/en/stable/engine_details/development/compiling/compiling_for_web.html)。

今回は Emscripten が未導入で、Webの実ビルドは実施していない。実際のnightly固定、ABI確認、エクスポート設定・wasm登録、ブラウザ上のロード・3D描画・決定論検証が残る。

## Windows での確認方法

### 最短の画面確認: WSLg

現状の Linux `.so` のまま `./tools/run-godot.sh` をWSLで実行すれば、WSLgが使えるWindowsデスクトップにGodotのウィンドウを表示できる。PNGもWindowsのファイルビューアーから参照可能。Windows版GodotはLinux `.so` をロードできないため、ネイティブ起動には下記のDLLが必要。

### Windows native: Rust MSVC

Windows側に rustup / stable Rust（MSRV 1.94以上）、Visual Studio 2022 Build Tools の C++ desktop相当（MSVC v143 x64/x86 + Windows SDK）を用意する。必要な管理者権限のある導入はユーザーが行う。Godot標準版4.7.2のWindows x64 ZIPは [公式配布](https://godotengine.org/download/archive/4.7.2-stable/) から取得する。[Rust MSVC前提](https://rust-lang.github.io/rustup/installation/windows-msvc.html)。

PowerShell、Windows上のリポジトリルート:

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
cargo +stable-x86_64-pc-windows-msvc build --locked -p chemifacta-godot --target x86_64-pc-windows-msvc
New-Item -ItemType Directory -Force game/bin/windows/x86_64/debug
Copy-Item target/x86_64-pc-windows-msvc/debug/chemifacta_godot.dll game/bin/windows/x86_64/debug/

$Godot = 'C:\Tools\Godot\Godot_v4.7.2-stable_win64_console.exe'
# 初回importの既報クラッシュを避け、拡張を起動時にロードする。
New-Item -ItemType Directory -Force game/.godot
$ExtensionList = 'game/.godot/extension_list.cfg'
if (-not (Test-Path $ExtensionList) -or -not ((Get-Content $ExtensionList) -contains 'res://chemifacta.gdextension')) {
    Add-Content -Encoding ascii $ExtensionList 'res://chemifacta.gdextension'
}
& $Godot --headless --path game --editor --import
& $Godot --headless --path game --script res://tests/smoke_test.gd
if ($LASTEXITCODE -ne 0) { throw 'Godot smoke test failed' }
& $Godot --path game
```

配布向けは `--release` を追加し、出力先の `release/chemifacta_godot.dll` を `game/bin/windows/x86_64/release/` へ配置する。`.gdextension` の debug/release x86_64 は登録済み。GodotのWindows export templatesも4.7.2を使用する。Godot exportがRustを自動コンパイルするわけではない。[gdext extension paths](https://godot-rust.github.io/book/intro/hello-world.html)、[Godot Windows export](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_windows.html)。

### Linux/WSL → Windows GNU クロスコンパイル

`x86_64-w64-mingw32-gcc` などの MinGW-w64 ツールチェーンが前提。今回このリンカーはなく、導入・クロスビルドは未実行。OSパッケージ導入が必要ならユーザー作業とし、ここではsudoを使わない。

```sh
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --locked -p chemifacta-godot --release --target x86_64-pc-windows-gnu
mkdir -p game/bin/windows/x86_64/release
cp target/x86_64-pc-windows-gnu/release/chemifacta_godot.dll game/bin/windows/x86_64/release/
```

Rust公式のGNU target検証基準は Binutils 2.44 / GCC 14.2 / mingw-w64 12.0.0で、古いdistro付属ツールチェーンでは失敗し得る。必要なランタイムDLLの有無も成果物とWindows実機で確認する。非WindowsからのMSVC targetはRust公式で未サポートなので、MSVC版はWindows側で作る手順を基本とする。[Rust cross compilation](https://rust-lang.github.io/rustup/cross-compilation.html)、[GNU target条件](https://doc.rust-lang.org/rustc/platform-support/windows-gnu.html)、[MSVC cross条件](https://doc.rust-lang.org/rustc/platform-support/windows-msvc.html)。

## 制約・M5への提案

- 化学式計算・元素一覧以外の実験装置、平衡計算UI、研究ノート、セーブ、3Dマップは未実装。M2の追加中核APIへのUI公開は次段階。
- アート・画像生成なし。必要なフォントは取得済み。有料物・追加アセットの依頼なし。素材の全文ライセンスと商用データの未処理事項は [assets/LICENSES.md](../../assets/LICENSES.md) を参照。
- Linux arm64用の取得ハッシュ・ライブラリパスは用意したが実機未確認。macOSは今回の対象外。Web／Windowsの手順は調査結果で、動作確認済みと扱わない。
- M5では同じThemeを使い、器具・試薬／実験台／対象詳細／研究ノートの4領域へ拡張する。現在のUI組立てを器具カード・測定値・出典注記などの独立シーンへ分けるのがよい。
- 中核の実験結果は数値、単位、誤差、出典、適用範囲を一緒に返すAPIにし、未知試料の観測結果と開発者向けの完全組成を分ける。UIに化学計算を複製しない。
- 保存・再現できる入力コマンドと結果スナップショットをRust側で用意し、UIは入力と表示を担当する。大きな結果一覧は必要に応じて仮想化し、更新頻度を測定する。

連携に使用したスキル: [Orca orchestration](/home/ktppp/.agents/skills/orchestration/SKILL.md)、[orca-cli](/home/ktppp/.agents/skills/orca-cli/SKILL.md)。
