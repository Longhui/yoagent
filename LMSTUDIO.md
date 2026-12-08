# 本地运行 yoagent CLI（LM Studio + Qwen3）

本项目自带一个示例 coding agent：`examples/cli.rs`。本文档说明如何在本机用
**LM Studio** 提供的 OpenAI 兼容接口运行它，默认模型为 `qwen3-8b`。

## 前置条件

1. **Rust 工具链**（stable，≥ 1.86）。未安装时：
   ```powershell
   # 国内建议用 rsproxy 镜像
   $env:RUSTUP_DIST_SERVER = "https://rsproxy.cn"
   $env:RUSTUP_UPDATE_ROOT = "https://rsproxy.cn/rustup"
   # 下载 rustup-init.exe 后：rustup-init.exe -y --profile minimal --default-toolchain stable
   ```
   依赖下载慢时，在 `%USERPROFILE%\.cargo\config.toml` 配置 rsproxy 源（本机已配置）。

2. **Git for Windows**（CLI 的 shell / 文件工具依赖 GNU `bash`、`find`、`grep`）。
   `yoagent.ps1` 会自动把 `C:\Program Files\Git\bin` 与 `usr\bin` 放到 PATH 前面。

3. **LM Studio**：
   - 加载模型（如 `qwen3-8b`），并在 **Developer → Start Server** 启动本地服务器；
   - 默认地址 `http://localhost:1234/v1`，无需 API Key；
   - 建议把加载时的上下文长度调大（代码按 128k 配置），避免长对话报上下文超限。

## 快速开始

三种方式任选其一：

```powershell
# 1) 任意目录（推荐；已安装到 %USERPROFILE%\bin 并加入用户 PATH）
yoagent
yoagent -Model qwen3-0.6b

# 2) PowerShell 脚本（在仓库根目录执行），支持临时覆盖模型/地址
powershell -ExecutionPolicy Bypass -File .\yoagent.ps1
powershell -ExecutionPolicy Bypass -File .\yoagent.ps1 -Model qwen3-0.6b

# 3) 直接运行已编译的二进制（不读配置文件）
target\debug\examples\cli.exe --api-url http://localhost:1234/v1 --model qwen3-8b
```

### 在任意目录启动

`yoagent.cmd` 安装在 `%USERPROFILE%\bin`，该目录已加入**用户 PATH**（原值备份在
`%USERPROFILE%\.yoagent\user-path-backup.txt`）。**新开一个终端**后即可：

```powershell
cd D:\some-project
yoagent            # agent 在当前目录工作，会话记忆也按该目录保存
```

- 启动器固定使用本仓库的 `lmstudio.toml`、`yoagent.ps1` 和
  `target\debug\examples\cli.exe`；仓库搬家时设置 `YOAGENT_HOME` 指向新位置，
  或直接编辑 `%USERPROFILE%\bin\yoagent.cmd`。
- 已经打开的终端不会自动刷新 PATH，重开即可。
- exe 不存在时，启动器用 `--manifest-path` 在仓库目录首次编译（不会在别的目录误编译）。

脚本首次运行会自动执行 `cargo build --example cli`。进入 REPL 后：

| 输入 | 作用 |
| --- | --- |
| 普通文本 | 发送给 agent（会流式输出并调用工具） |
| `/quit`、`/exit` | 退出 |
| `/clear` | 清空会话，并删除该目录已保存的历史 |
| `/model <name>` | 会话内切换模型（保留对话历史） |
| `Ctrl+C` | 停止当前运行（不会退出 REPL）；在提示符处 Ctrl+C 退出 |

## 配置文件

项目根目录的 `lmstudio.toml` 是唯一需要改的地方：

```toml
[server]
api_url = "http://localhost:1234/v1"

[model]
id = "qwen3-8b"

[cli]
# 可选：额外加载的 skills 目录（相对配置文件）
# skills = "./skills"
```

- `id` / `api_url` 的取值以 `GET http://localhost:1234/v1/models` 为准。
- 命令行参数 `-Model`、`-ApiUrl` 优先级高于配置文件。
- 想用别的配置文件：`-Config .\my-other.toml`。

## 可用模型（本机 LM Studio 示例）

| 模型 id | 说明 |
| --- | --- |
| `qwen3-8b` | 默认，支持工具调用 |
| `qwen3-0.6b` | 小模型，快速 |
| `qwen2.5-72b-instruct` | 大模型，慢但强 |
| `google/gemma-4-31b` | 备选 |
| `qwen3-8b` + `qwen3-0.6b` | LM Studio 已配置投机解码（draft model） |

切换示例：`yoagent -Model qwen2.5-72b-instruct`

## 联网搜索（SearXNG）

`examples/cli.rs` 支持可选的 `web_search` 工具（源码见
`examples/support/web_search.rs`）。设置了 `SEARXNG_URL` 且实例可访问时，
REPL 会多出这个工具；`yoagent` 会自动探测 `http://127.0.0.1:8080`
并在可用时设置它。

SearXNG 由脚本管理（只绑定 `127.0.0.1:8080`，配置在
`%LOCALAPPDATA%\yoagent-searxng\settings.yml`，缺失时脚本会自动生成）。
`searxng` 命令安装在 `%USERPROFILE%\bin\searxng.cmd`，任意目录可用：

```powershell
searxng            # 启动（幂等：首次创建配置和容器，已运行只做就绪检查）
searxng status     # 查看状态和是否可访问
searxng stop       # 停止
searxng restart    # 重启
searxng logs       # 最近 100 行日志
```

安装位置：`%USERPROFILE%\bin\searxng.cmd` + `%USERPROFILE%\bin\searxng.ps1`。
仓库里的 `searxng.ps1` 是源文件，存在时优先使用（编辑后立即生效）；仓库不在或
`YOAGENT_HOME` 指向无效路径时，自动使用 bin 目录里的副本。首次创建容器需要拉取
`searxng/searxng` 镜像；脚本会先检查本地镜像。

SearXNG 必须开启 JSON 输出（上面的配置里已包含）：

```yaml
search:
  formats:
    - html
    - json
```

用别的实例：启动前设置 `$env:SEARXNG_URL = "http://..."`。语言可用
`$env:SEARXNG_LANGUAGE = "zh-CN"` 指定（默认 `all`）。工具是否被调用由模型
决定；问「今日金价」这类实时问题时应会触发 `web_search`。

## 会话记忆

CLI 会把每个工作目录的对话历史自动保存到
`%USERPROFILE%\.yoagent\sessions\<目录名>-<hash>.json`（Unix 为
`~/.yoagent/sessions/`），下次在**同一目录**启动时自动恢复，可以直接接着聊。

- 每轮结束自动保存；在提示符处 Ctrl+C 直接退出也不会丢。
- 启动时会在 banner 下方展示**最近 10 条**对话（只显示用户/助手文本，跳过工具输出与压缩标记，每条截断到 100 字符）。
- `/clear` 同时清空内存历史和该目录的历史文件。
- `/model` 切换模型时**保留**当前对话。
- 不想记忆：启动参数加 `--no-memory`。
- 换存放位置：设置 `YOAGENT_SESSIONS_DIR`。
- 同一目录同时开多个 CLI 会互相覆盖（后保存的赢）。

文件是带信封的 JSON，可直接查看：

```json
{ "version": 1, "cwd": "E:\\work\\yoagent", "model": "qwen3-8b", "messages": [ ... ] }
```

注意：文件里包含完整对话和工具输出，可能有敏感信息；需要时手动删除或备份。

## Windows 兼容性说明（本仓库的本地改动）

上游代码在 Windows 上有两个工具会失效：`bash` 工具和 `list_files` 工具用裸命令名
启动进程，而 Windows 的 `CreateProcessW` **先搜索 System32、后搜索 PATH**，于是：

- 裸 `bash` 命中 `C:\Windows\System32\bash.exe`（WSL 启动器，未装发行版时报错）；
- 裸 `find` 命中 DOS 的 `find.exe`（不认 GNU 参数，报 `FIND: Parameter format not correct`）。

本地补丁如下（未提交 git，可用 `git diff` 查看）：

- `src/tools/mod.rs`：新增 `unix_bin(name)`，优先解析 Git for Windows 下的
  `usr/bin/{name}.exe`、`bin/{name}.exe`，并支持 `YOAGENT_UNIX_BIN` 环境变量覆盖；
- `src/tools/bash.rs`、`src/tools/list.rs`、`src/tools/search.rs`：改用该函数启动
  `bash` / `find` / `grep`。

相关单测：`cargo test --lib tools`（37 个用例已通过）。

## 故障排查

| 现象 | 处理 |
| --- | --- |
| `note: no prices ... timed out` | 用托管 provider 时拉取 models.dev 价格表超时，无害，只影响成本显示；本地端点（`--api-url` / ollama）已跳过拉取，不会再等待 |
| 提示无法连接 LM Studio | 确认模型已加载、Developer → Start Server 已开启、端口与 `lmstudio.toml` 一致 |
| 工具执行失败、模型提到 WSL | 确认用的是 `yoagent`（或 `yoagent.ps1`；已修正 bash/find 解析）；也可设置 `YOAGENT_UNIX_BIN=C:\Program Files\Git\usr\bin` |
| 长对话报上下文超限 | 在 LM Studio 中调大该模型的上下文长度 |
| 模型说无法获取实时信息 | 确认 `docker ps` 里 `yoagent-searxng` 在运行；`yoagent` 会自动设置 `SEARXNG_URL`，直接运行 `cli.exe` 时需手动设置 |
| 重启后没有恢复以前的对话 | 确认是在同一工作目录启动；看 banner 的 `memory:` 行；文件损坏会打印警告并从空历史开始（删掉该文件即可）；`--no-memory` 会禁用记忆 |
| 回复很慢 | Qwen3 默认开启思考模式（thinking）；可在 LM Studio 加载时关闭，或换更小的模型 |
| 想用 release 构建 | `cargo build --release --example cli`，然后把脚本里的 `target\debug` 改成 `target\release` |

## 参考

- 项目 README：`README.md` / `README.zh-CN.md`
- 示例源码：`examples/cli.rs`
- LM Studio 的 OpenAI 兼容接口：`POST /v1/chat/completions`，支持 `tools`
