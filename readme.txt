【说明】
1、松果（Nas.Net）桌面客户端，基于 Tauri 2（Rust）+ Vue 3，配合 Nas.Net 服务端使用。
   项目主页：https://github.com/leadiot/Nas.App 或 https://gitee.com/leadiot/Nas.App
2、桌面端提供 Windows x86_64 / Linux x86_64 发布包。
   Android 另有通用 APK、AAB 与按 ABI 拆分的专用 APK。Tauri 不能交叉编译，
   一个平台对应一台构建机，所以各平台包必须分别构建。
3、本目录下每个发布文件都附带同名 .sha256 校验文件，下载后请先校验（见文末）。

【文件名规则】
  Nas.Net_<版本>_<平台>-<架构>_<用途>.<后缀>
    平台-架构：windows-x86_64 / linux-x86_64
    用途：
      -setup.exe            Windows NSIS 安装包（同时是自动更新包）
      .AppImage.tar.gz      Linux 自动更新包（不是给用户手工安装的，请勿单独下载）
      .deb                  Linux Debian / Ubuntu 安装包
      .AppImage             Linux 免安装单文件，chmod +x 后直接运行
      -portable.zip         免安装通用包：解压即用，不写注册表、不装服务（见下节）
      .sig                  minisign 签名，仅供更新器校验，与同名更新包配对
      .sha256               SHA256 校验值

【选择哪个包】
  Windows：*-setup.exe（安装到系统，支持自动更新）；不想安装就选 *-portable.zip。
  Linux  ：*.deb（包管理器安装）或 *.AppImage（免安装单文件）；
           也可选 *-portable.zip，但目标机需已装 WebKitGTK 4.1 运行库。
  注意：*.AppImage.tar.gz / *.sig 是给程序内「检查更新」用的，
        普通用户不要下载它们。

【免安装通用包（portable）怎么用】
  这是与平台专用安装包并列的「通用版本」：不含安装程序，不修改系统设置，
  解压到任意目录即可运行，适合 U 盘随身带、多实例、或无管理员权限的环境。
  压缩包内为 Nas.Net/ 目录，其下内容：
    Windows  Nas.Net.exe + readme.txt
    Linux    Nas.Net（可执行文件，zip 内已写入 0755 权限）+ readme.txt
  启动方式（进入 Nas.Net/ 目录后）：
    Windows  双击 Nas.Net.exe
    Linux    ./Nas.Net        （若提示 Permission denied：chmod +x Nas.Net）
  数据默认写在启动目录下的 data/，可用 --app-data <路径> 或环境变量
  NAS_DATA_DIR 指定；从不同目录启动，就是互相独立的一套账号与同步状态。
  免安装版不参与程序内自动更新，升级时重新下载覆盖即可。

【自动更新】
  安装版启动后会读取 http://www.c-nas.net/updates/latest.json 检查更新。
  latest.json 由各平台的 -setup.exe / .AppImage.tar.gz 及其 .sig 汇总生成；
  发布后需连同安装包一起上传到更新源，客户端才会收到新版本。
  Android 与免安装通用包不参与自动更新。

【校验下载文件】
  Windows PowerShell：
    Get-FileHash .\Nas.Net_<版本>_windows-x86_64-setup.exe -Algorithm SHA256
  Linux：
    sha256sum Nas.Net_<版本>_linux-x86_64.deb
  把输出与同名 .sha256 文件里的值比对，一致再使用。
