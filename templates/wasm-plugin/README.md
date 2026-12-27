# Rust Wasm 插件构建与发布模板

这套模板为已有的 Pumpkin Rust 插件添加本地构建、拉取请求检查和 GitHub 发布流程。
适用于单个 Cargo 包，也可在 Cargo 工作区中选择一个插件包。

插件须能构建为 `wasm32-wasip3` 组件。模板默认检查 `pumpkin:plugin/metadata@0.2.1`，对应 [Pumpkin 0.3.1 的迁移示例](../../docs/plugin-migration.md)。
每次成功构建生成供服主安装的 `<插件名>.wasm` 和用于检查下载内容的 `SHA256SUMS`。

## 接入已有插件

1. 在**目标插件仓库根目录**执行以下命令，把路径换成本机的 Pumpkin_Agent 目录。如果已有同名工作流或脚本，先检查差异再合并。

   ```sh
   template=/path/to/Pumpkin_Agent/templates/wasm-plugin
   mkdir -p .github
   cp -Ri "$template/.github/." .github/
   ```

2. 在目标仓库的 `.github/plugin.env` 中填写 Cargo 包名和发布文件名。脚本会用 `CARGO_PACKAGE` 匹配 `[package].name`，并查找该包唯一的 `cdylib` 库目标，可以保留已有的 `[lib].name`。

3. 插件仓库须提交 `Cargo.lock`，供 `--locked` 构建使用。下面的配置会把 `example-plugin` 发布为 `ExamplePlugin.wasm`。[模板配置文件](.github/plugin.env)

   ```sh
   CARGO_PACKAGE=example-plugin
   PLUGIN_NAME=ExamplePlugin
   PUMPKIN_WIT_VERSION=0.2.1
   ```

   `PLUGIN_NAME` 以字母或数字开头，可包含字母、数字、点、下划线和连字符。商店条目的名称默认与它一致。如果商店名称包含空格或与文件名不同，在同一文件中另加一行 `MARKET_PLUGIN_NAME='Example Plugin'`。

4. 在插件的 `[dependencies]` 或工作区的 `[workspace.dependencies]` 中选择与宿主配套的 SDK。通过 `pumpkin_plugin_api::register_plugin!(ExamplePlugin)` 导出，构建时由 Cargo 获取 SDK，无需另行检出 Pumpkin 或复制 `wit/`。

固定到 [Pumpkin `7e06dabc2`](https://github.com/Pumpkin-MC/Pumpkin/tree/7e06dabc2)：
   ```toml
   pumpkin-plugin-api = { git = "https://github.com/Pumpkin-MC/Pumpkin.git", rev = "7e06dabc26eec3233cf2480e1c54fbecb8078135" }
   ```
使用最新正式发布版本：
   ```toml
   pumpkin-plugin-api = "0.3.0"
   ```
   仍需维护旧宿主时，可沿用 `pumpkin-plugin-api = "=0.3.0"`（锁定 `0.3.0+26.4-26.70`），并在 `.github/plugin.env` 中设置 `PUMPKIN_WIT_VERSION=0.2.0`。此变量只检查组件实际导出的版本。升级 SDK 需修改 Cargo 清单并更新锁文件。

5. 在 `Plugin::metadata()` 返回的 `PluginMetadata` 中读取 `PUMPKIN_PLUGIN_VERSION`。手动发布 `1.2.3` 时，服务端加载日志也会显示 `1.2.3`。本地未设置环境变量时使用 Cargo 包版本。

   ```rust
   version: option_env!("PUMPKIN_PLUGIN_VERSION")
       .unwrap_or(env!("CARGO_PKG_VERSION"))
       .into(),
   ```

## 本地构建

CI 使用 Rust `1.100.1`、WASI SDK `35.0` 和 `wasm-tools 1.264.0`。本地需要 Bash、`jq`、`awk`、`sha256sum`，并把同版本的 `wasm-tools` 放入 `PATH`。
以下命令适用于有 GNU coreutils 的 Linux 环境，从目标插件仓库根目录执行。有 C/C++ 依赖时，将 `/opt/wasi-sdk` 换成 WASI SDK 的实际安装位置。[工作流与工具链下载地址](.github/workflows/build.yml)

```sh
export RUSTUP_TOOLCHAIN=1.100.1
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --component rustfmt,clippy --target wasm32-wasip3
export WASI_SDK_PATH=/opt/wasi-sdk
export WASI_SYSROOT="$WASI_SDK_PATH/share/wasi-sysroot"
export CC_wasm32_wasip3="$WASI_SDK_PATH/bin/wasm32-wasip3-clang"
export CXX_wasm32_wasip3="$WASI_SDK_PATH/bin/wasm32-wasip3-clang++"
export AR_wasm32_wasip3="$WASI_SDK_PATH/bin/llvm-ar"
bash .github/scripts/build.sh
(cd target/release-assets && sha256sum -c SHA256SUMS)
```

示例配置下，最后一条命令应输出 `ExamplePlugin.wasm: OK`。[构建脚本](.github/scripts/build.sh) 检查格式，在 `rustc --print host-tuple` 指定的本机目标运行库单元测试，再对 `wasm32-wasip3` 运行 Clippy 和 release 编译。

脚本用 `wasm-tools validate` 验证组件，检查 WASI 导入是否属于 0.3，并比对组件的 `pumpkin:plugin/metadata` 导出与 `PUMPKIN_WIT_VERSION`。即使指定了其他 Cargo 输出目录，附件也在插件仓库根目录的 `target/release-assets/`。

将其中的 `.wasm` 放入目标测试服的 `plugins/` 目录，核对加载日志中的名称和版本，再执行插件提供的一项操作。所需宿主权限由插件元数据声明，测试服须按实际用途授权。对带独立 Web UI 的项目，另行打包前端资源。模板的正式版与商店流程会核对附件列表，默认只接受组件和校验文件。

## GitHub 发布

| 工作流 | 触发方式 | 结果 |
| --- | --- | --- |
| [Build](.github/workflows/build.yml) | 提交拉取请求 | 只读构建检查，两个文件可从该次运行的 `plugin-wasm` 工件下载，保留 7 天。 |
| [Nightly](.github/workflows/nightly.yml) | 推送到任一分支 | 以本次推送的最后一个提交构建 GitHub 预发布版，标签为 `nightly-YYYY-MM-DD-<提交前12位>`，日期取 UTC。 |
| [Releases](.github/workflows/release.yml) | 在 **Actions → Releases → Run workflow** 手动触发 | `1.2.3` 和 `v1.2.3` 都会发布正式版 `v1.2.3`。默认仅发布到 GitHub。 |

### 随构建附上提交更新记录

模板生成的 GitHub 发布说明包含本次构建的提交链接。按迁移指南交付更新记录时，可在目标项目的构建摘要或发布说明中追加本次包含的提交短哈希和标题。多次提交一起推送时，Nightly 可取推送前后两个提交之间的记录，正式版可取上一正式版标签到本次提交之间的记录。

下面的命令适用于本地已有这两个版本历史的仓库，把占位值替换为实际提交或标签。

```sh
previous_ref='<上一次推送的提交或上一正式版标签>'
current_ref='<本次构建的提交>'
git log --reverse --format='- %h %s' "${previous_ref}..${current_ref}"
```

首次构建没有上一个版本时，至少记录本次提交的短哈希和标题，可用 `git log -1 --format='- %h %s' HEAD` 取得。复用以上命令到 CI 时，检出范围要覆盖所选的两个版本。[模板的发布说明生成脚本](.github/scripts/publish.sh)

## 可选的 Pumpkin Market 发布

在 [Pumpkin Studio](https://market.pumpkinmc.org/dashboard/plugins) 查找已有条目。首次上架先创建草稿，上传图标，按需附实机截图，填写分类、关键词、安装步骤、依赖、权限和升级注意事项。分别填写 `en-US` 和 `zh-CN` 的介绍及命令说明。若中文预览回退到英语，补齐通用中文 `zh`，再切换两种语言复查。游戏内的 `en_us`、`zh_cn` 是另一套语言标识。

在插件仓库的 **Settings → Secrets 和 variables → Actions** 中分别配置两项。

| 位置 | 仓库配置名 | 值 |
| --- | --- | --- |
| Variables | `PUMPKIN_MARKET_PLUGIN_ID` | Studio 管理地址 `/dashboard/manage-plugin/12345` 中的数字 `12345`。公开页面的短码不能用于此处。 |
| Secrets | `PUMPKIN_MARKET_TOKEN` | 商店令牌，需有 `plugins:read`、`plugins:update`、`plugins:versions:upload` 和 `plugins:publish` 权限。读取隐藏草稿的开发者看板还需 `analytics:read`。 |

发布前检查源码链接和更新日志。[上传脚本](.github/scripts/publish-market.sh) 将 GitHub Release 链接和 SHA-256 写入更新日志，并据此识别重复上传。私有仓库的链接对普通玩家不可用。若要提供双语日志，首次上传前调整脚本中的 `notes`，保留校验和，同一版本重试时保持内容一致。

在 **Releases** 勾选商店上传，已有正式版可用相同版本号补传。[工作流](.github/workflows/release.yml) 下载原附件、核对 SHA-256 并上传至 `stable`。

对照 Studio 的版本、API 和原始文件校验和，记录审核状态。草稿或被退回的条目在资料齐备后提交审核。`under_review` 时跳过重复送审属正常，`published` 才表示公开上架。

## 常见问题

| 现象 | 核对方法 |
| --- | --- |
| 报错 `Expected one cdylib target` | 在仓库根目录运行 `cargo metadata --locked --no-deps --format-version 1`。核对包名和库目标，并确认所选包在 `[lib]` 中声明了 `crate-type = ["cdylib"]`。 |
| 报错 `Expected pumpkin:plugin/metadata@…` | 先核对打包的库是否为插件入口，确认已调用 `register_plugin!`。比较组件导出、锁文件中的 SDK 来源与 `PUMPKIN_WIT_VERSION`。 |
| 构建通过，宿主报告接口不匹配 | 用 `wasm-tools component wit <组件路径>` 查看实际导入和导出。比对宿主首条加载错误、SDK 锁定版本、Wasm API 和 WASI 版本。 |
| 停服提示 `Commands of the plugin stay in the command tree` | 宿主会将已注册命令的插件保留到重启。检查停服是否正常完成，替换组件后完整重启并核对加载版本。 |
| 商店显示 0 权限，插件需要读写数据 | 对照 `Plugin::metadata()`、宿主加载日志和 `pumpkin.toml` 的 `[plugins.overrides.ExamplePlugin]`。按需配置 `allowed_permissions = ["fs.read.data", "fs.write.data"]`。让插件保存一条数据，重启后检查能否读到它。 |
| 上传日志中 `MARKET_PLUGIN_ID` 为空 | 工作流读取 `vars.PUMPKIN_MARKET_PLUGIN_ID`。若只建了同名 Secret，在 **Variables** 补填数字 ID，保留令牌密钥，用 **Re-run failed jobs** 重试，无需重发 GitHub 版本。 |
| 审核步骤提示资料缺失 | 在 Studio 补齐所列项目，再用 **Re-run failed jobs** 继续。 |

模板改编自 PumpGsit 的构建与发布脚本，保留其 GPL-3.0-only 许可证。[来源提交](https://github.com/Q2297045667/PumpGsit/tree/e061ad93b8638b000ebea8f434a4786621dbcc41/.github) · [模板许可证](.github/LICENSE-Pumpkin-build)
