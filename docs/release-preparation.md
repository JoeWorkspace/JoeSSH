> 2026-10-24: The current maintenance candidate is `0.1.0-beta.30` / MSIX
> `1.1.30.0`, based on protected-main beta.29 source plus the reviewed fixes.
> Partner Center verified Submission 8 / `1.1.29.0` as currently published on
> 2026-10-24; use that version as the new upgrade baseline. Use the
> [maintenance release entry](desktop-maintenance-release-2026-09.md) and
> [beta.30 notes](release-notes/0.1.0-beta.30.md). Earlier package, tag and
> qualification statements below are historical references. A future source-only
> tag is `v0.1.0-beta.30`; create it only after the exact-candidate gates pass.

# JoeSSH 0.1.0-beta.26 Store 修复候选发布准备手册

> `v0.1.0-beta.18` 是仅有远端标签的历史预检点，`v0.1.0-beta.20`、
> `v0.1.0-beta.21` 与 `v0.1.0-beta.22` 的 GitHub 记录永久保持零上传资产；这些历史版本
> 都不得删除、移动、补传二进制或复用。`0.1.0-beta.23` / MSIX `1.1.23.0`
> 本地资格验证尝试也必须保留且不得提交。`0.1.0-beta.24` / MSIX
> `1.1.24.0` 的源码与失败资格验证证据同样保持不可变，不得提交或复用。
> `0.1.0-beta.25` / MSIX `1.1.25.0` 的严格 WACK 资格验证在 Requirement 26、
> TEST 92 `DPIAwarenessValidation` 返回 required warning；该包与全部证据保持
> 不可变，已经废弃，不得提交或复用。本手册只操作新的 `v0.1.0-beta.26` 候选。

本手册是个人维护者的 Windows-first 收口入口。当前代码版本是
`0.1.0-beta.26` 候选，映射 MSIX `1.1.26.0`：GitHub 侧仍是零上传资产的 source
prerelease，唯一二进制交付路径是 Partner Center 中单独提交的 MSIX。现有
`1.1.22.0` 商店包不代表这个新版本已构建、获批或发布，也不代表付费版。
任何门禁失败都表示继续准备，不表示可以通过改文案、改 JSON 或
手工上传来绕过。

## 本轮目标与边界

- 第一条用户验证路径：Windows Desktop 邀请测试。
- 第一条公开分发候选：JoeSSH Community 的 Microsoft Store 路径。
- Community 的 SSH、PTY、SFTP、端口转发、host-key 保护和本地配置保持
  免费、MIT 许可。
- Founder/Pro 目前只是价格与付费价值假设；托管 Sync、团队 SaaS、SLA、
  macOS/Linux 商业支持和 Mobile 公开分发均不在本轮承诺内。
- 不把 GitHub Actions 候选、未签名安装包或本地生成的 JSON 称为商店
  认证证据。

完整公开 Desktop/Web/Sync 多平台发行仍由
[Public Beta release checklist](release-checklist.md) 管理。它与本手册的
Windows-first 邀请/Store 候选不是同一发布档案，不能互相冒充证据。

## 1. 源码收口

只在健康 Git worktree 中执行：

```powershell
npm run release:history-secret-scan
npm ci
npm run qa:release-preparation
npm run qa:beta:windows:contract
npm run qa
```

第一遍完整历史泄密扫描必须发生在安装任何第三方依赖之前；`npm ci` 之后的
`qa:release-preparation` 会再次执行同一真实扫描，并补齐发布合同检查。两次扫描都
必须使用精确的 Gitleaks `8.30.1`，不能用合同测试或工作区扫描代替。

在一次性 Windows 发布机上，再运行带真实本地 OpenSSH fixture 的门禁：

```powershell
npm run qa:beta:windows:fixture
```

`qa:release-preparation` 会先执行新增发布合同和 Community 商业边界检查，
再实际调用 `release:history-secret-scan` 扫描所有 Git refs 的完整历史。它不
证明证书、商店、支付、远端仓库设置或真实设备已准备好。

本地和 CI 的可复现工具链固定为 Node `22.22.2`、npm `10.9.7`、Rust
`1.96.0` 与 cargo-audit `0.22.2`。`rust-toolchain.toml`、Cargo
`rust-version`、所有 `setup-node`/`dtolnay` step 和结构化合同必须保持一致；
所有 workflow `npx` 调用都使用 `--no-install`，缺失本地依赖时直接失败。
`.gitattributes` 将源码、lock、配置和发布输入统一为 LF，并显式保护二进制
产物不受换行转换影响，避免 Windows 与 CI 对同一输入计算出不同 hash。

发布机必须在 `PATH` 中提供精确的 Gitleaks `8.30.1`；缺少工具或版本不一致
都会明确失败。仅需调试合同测试时可运行
`npm run qa:release-preparation:contracts`，但该命令不包含真实历史扫描，
不能作为 CI 或发布证据。

```powershell
npm run release:history-secret-scan
```

CI 的 Ubuntu lint job 会从 Gitleaks 官方 `v8.30.1` release 下载
`gitleaks_8.30.1_linux_x64.tar.gz`，在解压前验证官方 SHA-256
`551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb`，
再校验二进制版本。lint checkout 使用完整历史（`fetch-depth: 0`），并在
`npm ci` 或任何第三方 lifecycle script 运行前，通过受校验二进制的绝对路径
执行第一次真实扫描；`.gitleaks.toml` 与 `.gitleaksignore` 也由固定 SHA-256
约束。依赖安装后的发布准备门禁仍显式传入同一绝对路径，不依赖可被安装脚本
改写的 `PATH`，不得改回 shallow clone 或把首次扫描移到依赖安装之后。

该命令使用 100% redaction，不向仓库写 report。任何 finding 都先按真实凭据
泄露处理并轮换；历史改写会影响所有协作者和标签，必须另行评审，不能由扫描
脚本自动执行。

仓库仅忽略 18 个已人工复核的历史测试/演示 fixture，以及 2 个与官方归档逐字节
核对的 node-forge 上游源码/文档误报（见 [backport 记录](node-forge-backport.md)），并以
`commit:file:rule:line` 精确 fingerprint 绑定在 `.gitleaksignore`。检查脚本会
拒绝任何额外 fingerprint，也会拒绝在 `.gitleaks.toml` 添加规则级 allowlist；
因此未来提交中即使出现相同形态的值，也必须重新报警和评审。

后 9 条来自 `origin/archive/nas-20261115-fa4adecc76/...` 归档快照分支：6 处
`curl-auth-user` 是 `atlas:hunter2` 这类 redact 测试语料，3 处 `generic-api-key`
是 `db-replica-03` 这类主机名字面量。它们既不在 `main` 的可达历史里，也不在
当前工作树里，命中纯粹因为 CI 以 `--log-opts=--all` 扫描全部 ref。归档快照
按设计逐字节保留，不做历史改写；这些 fingerprint 由 SHA-256 钉在 CI 与
`scripts/check-git-history-secrets.mjs` 中，新增任何一条都必须同步更新四处钉值。

## 2. 远端 GitHub 控制

以下命令只读，不会修改仓库、环境、secret、Actions 或账单：

```powershell
npm run release:github-controls -- --repo JoeWorkspace/JoeSSH
```

发布前必须全部为 PASS：

- 仓库公开，默认分支为 `main`；
- `main` 必须通过
  `/repos/<owner>/<repo>/branches/main/protection` 暴露可读取的直接 classic
  branch protection：精确要求 GitHub Actions App 提供的
  `Public Release Readiness`，要求 PR、线性历史和讨论全部解决，对管理员同样生效且
  没有 PR bypass allowance，并阻止 force-push 与删除；当前单维护者模式把审批数
  固定为 `0` 并关闭 latest-push approval，由维护者在最新 push 后复核最终 diff，
  因为 GitHub 不会把 PR 作者对自己 PR 的批准计入门禁；这属于自审，不是独立审核。
  active ruleset 可以追加更严格约束，但不能替代这套直接保护；
- Private Vulnerability Reporting 已启用；
- `windows-invite-stage-a` 与 `windows-release-stage-b` 环境都把仓库所有者设为
  required reviewer，允许 self-review、阻止 admin bypass，且只允许 protected
  branches；这是单维护者的人工暂停点，不得表述成独立安全审核；
- 正式 Desktop 签名自动化保持禁用；repository scope 不得存在历史
  Windows/macOS 签名与公证 secret，敏感签名材料留在仓库外，unsigned workflow
  不能生成正式签名证据；
- Actions artifact/cache 摘要可读；
- 维护者在 GitHub Billing 页面确认仓库保持 public、只使用 standard hosted
  runners、未启用 larger runner，artifact/package 与 cache 未超过免费额度，并
  通过零付费预算或不配置付款方式让超额使用直接被阻断；随后使用
  `--confirm-billing-ready` 记录人工确认。GitHub Free 不要求充值。
- Store policy 使用的 fine-grained token 由操作员在仓库外复核 owner、唯一目标
  仓库、只读权限、到期时间与审计记录；workflow 只能限制自己的 GET 调用，
  不能证明管理员没有给 token 额外权限。

脚本不会删除 artifact/cache，也不会替维护者修改任何远端设置。

## 3. 商业与政策门禁

免费 Community 源码边界：

```powershell
npm run qa:commercial:community
```

Microsoft Store 政策边界：

```powershell
npm run release:windows-store:policy-preflight -- `
  --partner-identity reports/handoff/windows-store/partner-center-identity.json `
  --support-url "https://<真实域名>/support" `
  --privacy-url "https://<真实域名>/privacy" `
  --confirm-public-links
```

该命令通过单一 wrapper 接收 `npm run --` 后的参数：它从 gitignored 的规范
Partner Center identity 文件读取卖方/Windows 法定发布者，不在命令行或报告中
打印个人姓名；Privacy/Support URL 同时传给 commercial 和未登录网络 checker，
远程页面必须包含同一精确姓名，但仓库内政策源文件不得包含它。URL 不得带 query，
避免预览 token 进入 argv 或检查报告。
不要把姓名改回 argv，也不要把两个 checker 拆成 shell 尾接命令，否则会泄露
命令历史，且 npm 追加的参数只会到达最后一个进程。

未来付费边界：

```powershell
npm run release:commercial:preflight -- `
  --seller-name "<真实卖方名称>" `
  --merchant-of-record "<真实 MoR 法定名称>" `
  --eu-market-scope "<not-offered|business-only|consumer-microenterprise-exempt|consumer-in-scope>" `
  --governing-law "<真实适用法律与强制消费者权利说明>" `
  --support-url "https://<真实域名>/support" `
  --privacy-url "https://<真实域名>/privacy" `
  --checkout-url "https://<真实结算域名>/<产品>" `
  --customer-portal-url "https://<真实结算域名>/<客户入口>" `
  --confirm-public-links `
  --confirm-live-commerce `
  --confirm-eu-accessibility-assessed
```

免费 Store 模式当前应当失败，直到 `SUPPORT.md`、`PRIVACY.md`、真实卖方和
未登录可访问的支持/隐私 URL 完成并由维护者显式确认。Paid 模式还必须完成
退款、销售条款、卖方/商标主体、MoR、适用法律、客户入口、真实购买、交付、
恢复、取消、退款、失败付款和提现演练。`{{...}}` 不是待发布文案，而是故意
保留的阻断器；删除占位文字本身不会让门禁通过。

`.github/FUNDING.yml` 当前只链接仓库内的自愿支持说明页；
`.github/funding-operator-attestation.json` 使用精确 `repository-link-unverified`
状态，绑定该 URL，但日期为空且五项付款/运营核验均为 `false`。这不会声称已经完成收款人、
小额付款或提现验证。若以后改为直接外部收款链接，两个文件必须在同一审核 commit
中绑定完全相同的 URL、五项 `true` 和不超过 180 天的真实验证日期。自愿支持与
购买软件权益必须始终明确分开。

## 4. Windows 邀请测试

Stage A 只用于 3–5 名可信技术测试者：

1. 确认仓库仍为 public，并用只读门禁复核现有的 protected `main`、PVR 和
   `windows-invite-stage-a` 环境；这些控制已经配置，不要重复创建。
2. 从 protected `main` 手动运行
   `.github/workflows/windows-invite-beta.yml`。
3. 在与构建 runner 分离的干净环境核对 workflow summary 中的完整 commit、
   artifact ID/digest 和安装包 SHA-256。
4. 在隔离 Windows VM 完成安装、启动、host-key、PTY、SFTP、端口转发、
   重启、卸载/回滚和 Defender 检查。
5. 使用 `release:desktop:promote:windows-invite` 生成不可覆盖的 Stage A
   邀请批准证据。

Stage B 仍是明确 No-Go。可信 Authenticode、时间戳、Defender、干净 VM、
零 P0/P1、维护者最终 diff 自审和与构建 runner 分离的复核未全部形成证据前，
不扩大到 10–30 人，也不收费。维护者批准属于自审，不是独立审核。
详见 [Windows invite Beta playbook](windows-invite-beta.md)。

## 5. Microsoft Store 候选

MSIX 可行性阶段已经结束。beta.26 的正式主路径是由受保护 `main` 的精确源码
生成 Store-unsigned MSIX，再分别完成签名 provenance、hosted candidate 验证、
独立 native qualification 和 Partner Center 认证。旧 MSIX Packaging Tool/Sandbox
转换脚本只保留作隔离诊断，不得作为正式 beta.26 producer 或复用
beta.23/beta.24/beta.25 包。

beta.26 的源码修复绕过 `tauri-winres` 对 inline manifest 的逐行序列化，关闭
默认 manifest，再让 Windows Resource Compiler 把审核后的无 BOM UTF-8 文件按
字节直接嵌入为唯一的 `RT_MANIFEST/#1`。source build 必须在编译后和 MSIX
pack/unpack 后都运行 raw PE gate：要求 PE32+、唯一 type 24 / ID 1 / en-US 1033
资源、首字节为 `<`，且原始字节与审核源文件完全相同。XML 语义检查或 `mt.exe`
成功不能代替这项原始字节门禁。

正式步骤如下：

1. 本次发布已经确认由无公司的个人维护者以免费、开源、非商业 Community
   项目发布，因此使用 Individual onboarding。完成个人身份验证后，法定发布者
   必须逐字采用 Partner Center 显示的本人姓名；不能使用 `JoeSSH`、
   `JoeSSH Project`、GitHub 用户名或虚构工作室名。随后保留产品名称并复制真实
   package identity。Individual 不能原地转换为 Company；如果以后改为以
   自由职业、个体经营或其他商业身份发布，应在商业活动开始前重新核对资格并
   单独办理适用的 Company 路径。
2. 候选 PR 合并后，等待 protected `main` 的精确 commit 完成全部 14 项必需 CI。
   在该 commit 上手动运行 `.github/workflows/windows-store-build.yml`，传入完整
   `reviewed_sha`、canonical public `partner_identity_base64` 和 1–30 天 retention。
   `build` job 必须经过 `windows-release-stage-b` 人工批准，使用锁定的 Node、npm、
   Rust；Windows SDK 与 MakeAppx 取自同一 runner-discovered SDK，其版本和工具
   hash 写入 predicate。从源码编译 Store surface，做 pack/unpack payload roundtrip，
   并分别上传 raw MSIX、download-safe transport 和 build/legal evidence。
3. 同一 workflow 的 `attest` job 必须重新下载相同 run 的 raw bytes 和 predicate，
   在申请 OIDC 前复核文件名、大小、SHA-256、source SHA、workflow/run/attempt 和
   validation flags，再生成默认 SLSA 与 JoeSSH build-bindings 两份 Sigstore bundle。
   这些 attestation 证明 producer/source/bytes 绑定，不证明安装、WACK、Store
   签名、认证或发布；bundle 刚生成时仍是 pending evidence，不能由 producer 自己
   的成功状态代替独立验证。
4. 在 artifact 到期前下载并保留同一 run 的 transport/raw MSIX、evidence 与两份
   attestation bundle。raw artifact 供同-run `attest` 以 `skip-decompress` 读取；
   download-safe transport 是零压缩 ZIP，维护者可以解包，但解出的 MSIX 文件名、
   大小和 SHA-256 必须与 raw/predicate 完全一致。逐项复核 artifact ID、digest、
   expiry、predicate SHA-256 和完整 source binding；任何候选字节变化都阻断。记录
   本次精确 run/attempt 和三项 artifact ID，稍后作为同一 source commit 上 candidate
   workflow 的受控输入。通用 verifier 必须已经随该 source commit 审核合并，不能在
   source build 后再提交写死 tuple 的代码；否则源码 SHA 变化会造成无法闭合的重构建
   循环。candidate workflow 现场复核 live artifact metadata、subject digest、repository、
   workflow、ref、SHA、run/attempt、证书身份、transparency log、trusted root 与自定义
   predicate，并把实际 artifact digests、predicate/bundle hashes 写入 receipt。该
   receipt 通过前两份 bundle 都不能计入发布证据。直接 HTTPS URL 加 SHA-256 只能
   作为传输诊断，不能替代这份 authenticated provenance receipt。
5. 用修复后的离线 native-verification harness 在全新 Windows Sandbox/VM 对精确
   MSIX 运行 baseline upgrade、marker 保留、uninstall、clean install、launch、
   SSH/PTY/SFTP/forwarding/WebView2 生命周期检查和 WACK。所有 required WACK
   tests 必须通过；optional findings 和 warning 必须原样记录并单独评审，不能隐藏。
   harness、七组件 toolchain manifest、精确入口与 evidence schema 由
   [native verification bundle contract](windows-store-native-verification.md) 固定。
6. 如果正式 MSIX 主路径出现新的、可复现且无法修复的真实兼容阻塞，才可以另开
   PR 评估 NSIS fallback。NSIS 必须在 workflow 外用公开信任 CA 证书和可信时间戳
   签署安装器及所有已安装 PE，使用不可变带版本的公开 HTTPS URL，并记录完整
   fallback justification；不能把旧的一天试验当作现成豁免。
7. 用只读门禁复核现有受保护的 `windows-release-stage-b` environment；该环境
   已经配置，不要重复创建。配置仍缺少且始终必需的
   `ATLASTERM_WINDOWS_LEGAL_PUBLISHER` 和只读 policy token。只有已经证明
   MSIX 兼容阻塞、明确回退 EXE 时，才额外配置公开的证书 subject/thumbprint
   变量；MSIX 不要求也不允许伪造证书身份。hosted candidate 的 `policy/verify`
   jobs 不得配置签名 secret、OIDC、self-hosted signer 或本地 handoff。source
   producer 的 `build` job 同样没有 OIDC；只有已隔离且先复核同一 run 字节的
   `attest` job 必须保留 `id-token: write`，用于生成两份 Sigstore attestation。
8. 确认通用 fail-closed verifier 已包含在 producer 的同一个 protected `main` 精确
   commit 后，手动运行 hosted-only
   `.github/workflows/windows-store-candidate.yml`，选择
   `candidate_source=github-actions-artifact`，传入与 producer source SHA、当前
   `github.sha` 完全相同的 `artifact_source_sha` 和 `reviewed_sha`，以及
   `expected_sha256`、canonical `partner_identity_base64` 和步骤 4 记录的精确
   run/attempt/三项 artifact ID；`artifact_url` 必须严格为空。HTTPS/EXE legacy
   回退则相反：只传不可变 `artifact_url`，五项 Actions selector 必须全部为空，
   且不能声明 authenticated provenance。`candidate_format` 默认 `msix`；选择 `exe` 时必须
   提交 40–1000 字符、无占位/控制字符的 `msix_fallback_justification`，选择 MSIX
   时该输入必须为空。verify job 必须先生成并复核 provenance receipt，再进入候选
   preflight；不得通过后续源码 revision 批准同一包。
9. 无签名权限的 hosted `verify` 必须先运行
   `npm run qa:windows-store-surfaces:runtime`，对真实 Store 构建执行静态合同与
   Playwright 窄窗口、明暗主题、快捷键、命令面板和隐藏功能入口检查，再验证
   EXE 的安装器/已安装 PE 签名、
   时间戳、静默安装/卸载，或验证 MSIX identity/manifest/Store-signing 状态；
   两条路径都必须复核法律资源、四份 SBOM、真实 Store surface、commit 和
   托管字节 SHA-256，并在执行候选前后比较 clean HEAD、workflow、完整 Store
   `dist` 与法律/SBOM hash。该同 runner 基线只阻断普通污染，不替代隔离
   clean VM 或 authenticated provenance。
10. 在与构建 runner 分离的 clean VM 中复核 exact SHA-256 候选和托管证据；
    不能把会执行未经信任 native binary 的同一 hosted runner 当作独立
    provenance 信任根。
11. 完成 Windows App Certification Kit、Partner Center 提交、认证、更新和
    回滚演练后，才可以展示 Store 徽章。

本地 `release:windows-store:build` 与 `--artifact` 预检只用于隔离开发机诊断，
不在 privileged workflow 中，其本地 JSON、checksum 或安装包不能作为正式发布证据。

Partner Center 的 en-US/zh-CN 文案、截图计划、隐私声明、账号类型、Markets、
Discoverability 与许可证字段由
[Microsoft Store listing draft](microsoft-store-listing-draft.md) 管理。该文件仍是
fail-closed 草案，不能替代真实的发布者身份、公开链接、候选截图或商店认证证据。

Tauri 2 不原生生成 MSIX。正式 source producer 会编译 Tauri executable 后使用
runner-discovered 同一 Windows SDK 的 MakeAppx 生成并 roundtrip 验证 MSIX，并把
SDK 版本与工具 hash 写入 predicate；不能把 NSIS 改后缀、
把旧 Packaging Tool 输出冒充 source build，或把未认证包写成 “Store 已签名”。细节见
[Windows Store release guide](windows-store-release.md)。

## 6. 版本、标签与发布证据

- 旧的 `v0.1.0-beta.9` 标签永久保留，不移动、不覆盖。
- `0.1.0-beta.20` 永久限定为零上传资产的 source-only prerelease；不能在发布后
  补传 Desktop、Web、Sync、Mobile、Store 或其他二进制制品，也不能复用标签。
- `0.1.0-beta.21` 的 GitHub Release 同样永久保持零上传资产，不补传或复用。
- `0.1.0-beta.22` 的 GitHub Release 也保持零上传资产；其 x64 MSIX 只能作为
  精确受保护 `main` 候选，经 Partner Center 单独提交和认证。
- `0.1.0-beta.23` / MSIX `1.1.23.0` 是已被替代的本地资格验证尝试；保留其
  失败证据，不提交、不修改，也不复用它的包文件或验证结论。
- `0.1.0-beta.24` / MSIX `1.1.24.0` 的 source producer 与失败资格验证证据保持
  不可变；该包已被替代，不提交、不修改，也不复用。
- `0.1.0-beta.25` / MSIX `1.1.25.0` 的 WACK Requirement 26、TEST 92
  `DPIAwarenessValidation` required warning 原样保留；该候选已废弃，其包、
  source build、hosted 或 native evidence 均不得提交、修改或复用。
- `0.1.0-beta.26` 是新的独立修复候选；GitHub Release 仍须零上传资产，
  MSIX `1.1.26.0` 单独完成资格验证和认证。
- 只有候选改动已通过 PR 合并到受保护的 `main`、目标门禁全部绿色，且外部
  blocker 已关闭后，才创建指向精确候选 commit 的
  `v0.1.0-beta.26` annotated tag。
- 确认 `reports/release/` 没有任何文件后，依次运行：

  ```powershell
  npm run release:source-prerelease -- --confirm-billing-ready --dry-run
  npm run release:source-prerelease -- --confirm-billing-ready
  npm run release:source-prerelease:verify
  ```

  专用入口先创建私有 draft，复核零资产、精确 tag、受保护 `main`、required
  check 和 GitHub controls，再直接发布并独立验证；本轮不存在需要重新下载和
  复核 SHA-256 的上传制品。

- `npm run release:publish-preflight` 是 beta.26 之后某个独立、未使用版本的完整
  Desktop/Web/Sync 多平台公开发行门禁，不得用于修改 beta.20、beta.21、beta.22
  或复用 beta.23/beta.24/beta.25/beta.26，也
  不是 Windows Store 候选的快捷通道。缺少 macOS/Linux 或正式 Desktop 证据
  时，它正确地保持失败。

## 7. 个人维护者的外部办理顺序

1. 重新确认 GitHub Free、standard hosted runners、artifact/cache 免费额度，
   并确保付费超额使用仍被阻止。
2. 重新运行只读 GitHub controls，确认现有 `main` 保护、PVR 和两个受保护环境
   仍通过；这些控制已经配置，不要重复创建。
3. 用 3–5 名可信测试者完成 Stage A，修完 P0/P1。
4. 以已确认的 Individual 类型办理 Partner Center、保留产品名，并按 protected
   source build、Sigstore attestations、hosted candidate、独立 WACK/lifecycle、
   Partner Center 的顺序完成 MSIX；只有新的可复现兼容阻塞才评估 NSIS 代码签名。
5. 当前 Community 发布保持 checkout、付费权益和付费支持全部关闭。仓库可以
   单独展示无回报的自愿支持页，但 Store 文案、应用界面、发布包、下载和更新
   不得链接或宣传该入口，也不能为了收款把当前免费 Store 分发描述成付费产品。
6. GitHub Funding 按钮只链接仓库内的自愿支持说明页，并保持
   `repository-link-unverified` 证据边界，不承诺软件权益，也不声称完成收款人、小额付款或提现验证。只有逐个
   完成页面中的收款方式资格、账号所有人、未登录桌面/移动展示、付款限制/非购买
   说明、小额付款与提现核验后，才可改为直接外部链接和 `verified` 状态。独立仓库
   支持页不得改变 Partner Center 对免费 Store 分发的账户资格判断。
7. 达到至少 10 名重复使用者和 5 名真实支持者后，只开始 MoR 申请、
   访谈和 Founder/Pro 非售卖原型；真正开售仍须达到 30 名外部 Windows 用户
   完成 SSH、且 10 人提出同一付费需求等更高门禁。
8. 托管 Sync 与团队服务延后，直到多设备/团队需求、备份恢复、账号删除、
   事故响应和个人值守能力都被证明。

## Go 条件

只有以下条件同时成立，才可以把候选称为“可发布”：

- 精确 commit 的源码、Windows fixture 和候选合同全部通过；
- 完整 Git 历史的 redacted Gitleaks 扫描通过；
- 远端仓库、PVR、分支和环境保护可由只读检查证明；
- 安装包签名、时间戳、SHA-256、安装/升级/卸载/回滚与安全扫描有绑定证据；
- 当前发布模式实际需要的 Store/支持/隐私主体和链接已配置并从未登录环境
  验证；只有付费发布才要求支付主体与链接；
- 没有开放 P0/P1，没有把待办模板或人工口头确认当成机器证据。
