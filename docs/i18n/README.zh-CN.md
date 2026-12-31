<p align="center">
  <img src="../../assets/logo.svg" width="96" alt="Fettle">
</p>

<h1 align="center">Fettle</h1>

<p align="center">照顾你笔记本电脑的 Windows 小工具。</p>

<p align="center">
  <a href="https://fettle-app.vercel.app">网站</a> |
  <a href="https://fettle-app.vercel.app/download">下载</a> |
  <a href="https://fettle-app.vercel.app/docs">使用指南</a>
</p>

<p align="center">
  <img src="https://img.shields.io/github/v/release/Abudora-0/Fettle?color=2A2450&labelColor=CFC6F5&label=release" alt="">
  <img src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-2A2450?labelColor=BDE8D3" alt="">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2A2450?labelColor=BFDDF4&logo=windows11&logoColor=2A2450" alt="">
</p>

<p align="center">
  <a href="../../README.md">English</a> |
  <a href="README.ur.md">اردو</a> |
  <a href="README.hi.md">हिन्दी</a> |
  <a href="README.es.md">Español</a> |
  <b>简体中文</b> |
  <a href="README.ar.md">العربية</a> |
  <a href="README.fr.md">Français</a> |
  <a href="README.pt-BR.md">Português</a>
</p>

Fettle 常驻托盘，负责电池、清理、硬盘、空间和备份。

## 能做什么

- 电池健康，以及在你设定的电量发出提醒。
- 清理前先列出要删除的内容，文件进入回收站，并且可以撤销。
- 硬盘健康和完整的 SMART 数据。
- 整个硬盘的空间地图，以及应用列表、书签和文件夹的备份。
- 内存：哪个程序占用了多少内存、是否属于 Windows，以及隐藏挖矿程序的迹象。
- 清理临时文件、缓存和旧安装包，并提供 Windows 自带的磁盘修复工具。

## 工作原理

<p align="center">
  <img src="../../assets/how-it-works.svg" alt="Fettle: 工作原理">
</p>

1. 一个小进程留在托盘，在后台进行检查。
2. 窗口打开时创建，关闭时销毁，所以常驻部分只占约 2 MB。
3. 需要管理员权限的工作由单独的辅助程序完成。

## 安装

[下载安装程序并运行](https://fettle-app.vercel.app/download)。安装程序没有代码签名，首次运行时 Windows SmartScreen 可能会提示。请选择**更多信息**，再选择**仍要运行**。

## 更多

- 这是简短版本。完整说明和编译方法请看[英文 README](../../README.md)。
- 欢迎报告问题和提出建议：[CONTRIBUTING](../../CONTRIBUTING.md)
- 许可证：[PolyForm Noncommercial 1.0.0](../../LICENSE)（仅限非商业用途）
