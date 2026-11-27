# TieZ 客户端发布流程

`versions.json` 是客户端版本号的唯一来源，分别记录：

- `stable.windows` / `stable.macos`：正式版
- `beta.windows` / `beta.macos`：群测试版

构建脚本会把目标版本同步到 `package.json`、`src-tauri/Cargo.toml` 和
`src-tauri/tauri.conf.json`，并校验更新接口、发布渠道与 Git 标签。

## 正式版

1. 更新 versions.json 中的 stable 版本，并在目标平台构建。Windows 用 npm run release:stable:win，macOS 用 npm run release:stable:mac。
2. 构建时使用分叉对应的 Tauri 签名私钥。公钥随应用分发，私钥保持在本机的用户目录或 CI 密钥库。后续更新继续使用同一签名密钥。
3. 在分叉 GitHub 仓库创建 Release。Windows 手工发布标签使用 fork-v<版本号>。先在草稿验证，再发布并设为 Latest。
4. 上传对应平台安装包、签名和 latest.json。清单中的 version 为应用 SemVer，platforms.windows-x86_64.url 为该版本的 GitHub Release 下载地址，signature 为 .sig 文件的文本内容。发布 macOS 时，同一清单还要包含已发布的 macOS 架构。
5. 发布后访问 /releases/latest/download/latest.json，核对清单版本、下载内容和升级签名。已装分叉版可从该地址检查更新。

## 测试版

测试版在 versions.json 使用 SemVer 预发布后缀。Windows 用 npm run release:beta:win，macOS 用 npm run release:beta:mac。构建准备脚本会恢复临时生成的配置。

需要向测试用户提供应用内更新时，在 GitHub 上发布测试资产，并将对应的 latest.json 放到 tiez-beta 标签的 Release。该 Release 使用预发布状态。测试版安装包会查询这份清单，稳定版可在设置中开启测试版提示。

## 便携版

Windows 便携 ZIP 包含 tiez-app.exe、data/ 和 README.txt。说明写明本次实际安装、手动升级和卸载步骤。便携版在分叉 Release 下载新版，退出应用后替换程序文件，保留原有 data/。
