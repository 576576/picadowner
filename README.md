<p align="center">
    <img src="https://github.com/user-attachments/assets/dc777941-f1ea-43f7-9c3a-dda16cbb7443" style="align-self: center"/>
</p>

# 哔咔漫画下载器
一个用于 manhuabika.com 哔咔漫画 pica漫画 bika漫画 PicACG 的多线程下载器，带图形界面，带收藏夹，下载速度飞快。图形界面基于 [GPUI](https://github.com/zed-industries/zed) + [GPUI Kit](https://gpui-kit.com)，全程 Rust，无 WebView。

在[Release页面](https://github.com/lanyeeee/picacomic-downloader/releases)可以直接下载

**如果本项目对你有帮助，欢迎点个 Star⭐ 支持！你的支持是我持续更新维护的动力🙏**

# 图形界面
![image](https://github.com/user-attachments/assets/5f798409-760f-4508-a686-38084afd91fd)

# 使用方法

1. 点击`登录`按钮完成登录(~~直接输入`Authorization`也行~~)，登录 token 会存入系统密钥链
2. 使用`搜索`、`收藏夹`或`排行榜`页签，选择要下载的漫画，点击后进入`章节详情`
3. 在`章节详情`勾选要下载的章节，点击`下载勾选章节`按钮开始下载
4. 下载完成后在`本地库存`中导出 CBZ / PDF，或点击`打开目录`查看结果
5. 点击`配置`可设置下载目录、导出目录和主题（默认`跟随系统`，也可选`浅色`或`深色`）

下面的视频是完整使用流程，**没有H内容，请放心观看**

https://github.com/user-attachments/assets/8d08bba1-851c-41e4-ba3e-66f99c7f614b

# 禁漫天堂下载器  
[![Readme Card](https://github-readme-stats.vercel.app/api/pin/?username=lanyeeee&repo=jmcomic-downloader)](https://github.com/lanyeeee/jmcomic-downloader)  

# 关于被杀毒软件误判为病毒

对于个人开发者来说，这个问题几乎是无解的(~~需要购买数字证书给软件签名，甚至给杀毒软件交保护费~~)  
我能想到的解决办法只有：

1. 根据下面的**如何构建(build)**，自行编译
2. 希望你相信我的承诺，我承诺你在[Release页面](https://github.com/lanyeeee/picacomic-downloader/releases)下载到的所有东西都是安全的。切勿轻信他人分享的文件，请**仅**在[Release页面](https://github.com/lanyeeee/picacomic-downloader/releases)下载。任何不是从该页面下载的版本均可能**已被篡改**并**真的包含病毒**(而非误报)，包括但不限于`网盘`、`通过邮箱或社交软件分享`、`issue或discussion里的文件`、`其他fork(仓库)`、`其他网站`

# 如何构建(build)

本项目已迁移到全程 Rust（GPUI + GPUI Kit），不再需要 Node / pnpm / WebView。

#### 前提

- [Rust](https://www.rust-lang.org/tools/install) 1.92+
- Windows 10+：MSVC 工具链（VS2022「使用 C++ 的桌面开发」负载）、Windows SDK，并确保 `cmake` 在 `PATH`
- macOS 15+：Xcode Command Line Tools
- Linux（以 Ubuntu 24.04 为例）：

```bash
sudo apt-get install -y gcc g++ clang cmake pkg-config libfontconfig-dev libwayland-dev libwebkit2gtk-4.1-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libvulkan1
```

运行 GPUI 应用还需要可用的 Vulkan 图形环境。

#### 步骤

#### 1. 克隆本仓库

```bash
git clone https://github.com/lanyeeee/picacomic-downloader.git
cd picacomic-downloader
```

#### 2. 构建(build)

```bash
cargo build --release -p picadowner-app
mkdir -p dist
cp target/release/picadowner dist/
```

Windows 下把 `cp` 换成 `copy target\release\picadowner.exe dist\`。  
最终可执行文件在 `dist/picadowner`（Windows 为 `dist/picadowner.exe`）。

#### 3. 运行

```bash
cargo run --release -p picadowner-app
```

#### 4. 制作 Windows 安装包（NSIS）

安装 NSIS 并确保 `makensis` 在 `PATH` 中：

```bash
makensis /DVERSION=0.9.0 installer/windows/nsis/picadowner.nsi
```

生成的安装包位于仓库根目录。

#### 测试

```bash
cargo test --workspace
```
# 提交PR
**PR请提交至`develop`分支**

**如果想新加一个功能，请先开个`issue`或`discussion`讨论一下，避免无效工作**

其他情况的PR欢迎直接提交，比如：
1. 对原有功能的改进
2. 使用更轻量的库实现原有功能
3. 修订文档
4. 升级、更新依赖的PR也会被接受

# 免责声明
- 本工具仅作学习、研究、交流使用，使用本工具的用户应自行承担风险
- 作者不对使用本工具导致的任何损失、法律纠纷或其他后果负责
- 作者不对用户使用本工具的行为负责，包括但不限于用户违反法律或任何第三方权益的行为
# 其他
任何使用中遇到的问题、任何希望添加的功能，都欢迎提交issue或开discussion交流，我会尽力解决

