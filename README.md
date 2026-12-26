# DiskLens 0.1.0

适用于 Windows 10 / 11 x64 的本地硬盘健康工具。需要 Microsoft Edge WebView2 运行时。可使用安装包，或完整解压 ZIP，在 DiskLens 目录中运行 DiskLens.exe，保留同目录的 DLL 和 binaries 目录。当前构建未签名。

## 使用

- 顶部切换物理硬盘，卡片直接显示盘符、类型、容量和型号，硬盘较多时向下换行排列，不左右滑动。点击「专业参数」展开 S.M.A.R.T. 表格，点击每行的问号查看含义。程序运行时约每 5 分钟刷新，保留最近 7 天温度采样。关掉程序就停止采样。
- 写入量按易读单位显示，整数部分不超过三位（如 312.1 GB、29.2 TB）。点击任意「通电时间」可在小时与天数之间切换，全应用同步并记住选择，再次点击切回。
- 窗口支持缩放快捷键（Ctrl 与加号、减号），布局随窗口大小自适应；右侧不再显示滚动条，仍可用滚轮或触控板滚动。
- 分数根据设备上报的告警、介质错误、损耗等信息估算。缺少关键读数时可能无法评分。高分也不能保证设备不会故障。出现风险时先备份。部分设备需要管理员权限，USB 转接、RAID 和特殊控制器可能无法提供完整数据。
- 「硬盘测速」需手动开始。先在目标盘用独占临时文件顺序写入 1 GiB，再以队列深度 1 依次测 4 KiB 随机读、随机写和 1 MiB 连续读、连续写，四项指标同时展示并一起存入测速记录，每个阶段约 5 秒，整个过程约 1 分钟。可停止，文件随句柄关闭删除。结果按十进制 MB/s 展示；旧版本留下的顺序或仅随机记录会标注「旧版顺序」「仅随机」。可在「双盘对比」分别选择两块硬盘，查看健康指标和各自最近的测速结果。
- 选中硬盘后可直接复制脱敏的健康信息，粘贴到网页版 AI。复制本身无需配置 AI。
- 在齿轮中选服务商并填写 API Key，点击「检测模型」后从下拉框选择并保存。支持 OpenAI、DeepSeek、通义千问、Anthropic、Gemini、本地 Ollama 和兼容接口。模型列表不可用时可手填。自定义服务仅应使用自己信任的地址。
- 发起「AI 分析」前可确认发送范围，报告按「序号 + 小标题 + 一句话说明」分条展示。测速面板可查询官方参数，以标准字段（顺序读写、最大传输速率、随机读写 IOPS、写入寿命、接口）逐项展示；厂商未公布的项目显示「未公布」。优先匹配内置的厂商资料，其他受支持型号由 AI 提供 1–3 个候选官方页面，逐个尝试并核对原文，每个数值都必须能在厂商页面原文中找到。官方数值是厂商标称峰值，连续读写可与实测顺序值对照；4 KiB 队列深度 1 的随机结果不可与高队列 IOPS 直接比较。
- 历史测速、分析报告和规格可在各自面板中删除。看到「未保存」时请在退出前保留需要的结果。

## 本机数据

SQLite 数据库位于 `%LOCALAPPDATA%\io.disklens.desktop\disklens.sqlite3`，存储温度、测速、诊断快照、报告、规格及非密钥设置。API Key 按服务商、协议和地址分开存入 Windows 凭据管理器。更换服务不会自动删除旧凭据。删除程序目录不会删除本机历史和凭据。

## 从源码构建

准备 Node.js 22.12+、Rust 1.88+、Windows C/C++ 工具链和 WebView2。以下命令在项目根目录执行。

```powershell
npm ci
npm run tauri -- dev
```

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml --release --features custom-protocol
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --release --all-targets --features custom-protocol -- -D warnings
./scripts/package.ps1
```

最后一条命令生成 release 下的免安装目录和 ZIP，追加 `-Installer` 可同时生成 NSIS 安装包。测试会操作独立的临时文件。额外的本机只读采集测试需在 cargo test 命令末尾追加 `-- --include-ignored`。单独运行浏览器开发页无法读取硬盘。

## 第三方组件

smartctl 来自 [smartmontools 7.5 Windows 发行版](https://github.com/smartmontools/smartmontools/releases/tag/RELEASE_7_5)。binaries 内含对应的源码压缩包、驱动器数据库、作者及许可文件。免安装包中的 THIRD-PARTY.txt 列出其他依赖与许可声明。
