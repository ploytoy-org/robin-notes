# 知更笔记 (Robin Notes)

[中文](./README.md) | [English](./README_en.md)

> 一只守在本地数字花园里的知更鸟——轻快、克制、属于你自己的开源 Markdown 笔记应用。

## 🌿 简介

**知更笔记（Robin Notes）** 是一款开源、跨平台、本地优先的 Markdown 笔记软件，使用全 **Rust** 与 **NSH** 构建。

如同不随候鸟迁徙、始终守在庭院中的知更鸟，你的每一篇笔记都将以开放的纯 Markdown 格式**离线保存在本地目录**中，无专有数据库锁定，随时可以自由迁移、备份或使用其他工具打开。

**支持的平台**：`Windows`、`macOS`、`Linux`、`Android`、`iOS`、`Web`。

## ✨ 核心理念

- **园丁之友** — 安静陪伴你长久耕耘自己的「数字花园」
- **守巢留鸟** — 纯本地文件系统存储，零黑盒数据库，数据主权完全归你所有
- **知更致新** — 「知」以沉淀见闻，「更」以迭代思考，轻巧干脆，专注写作本身
- **全 Rust 跨平台** — 桌面端、移动端与 Web 共享同一套 Rust 核心与原生界面

## 📝 许可证

[Mozilla Public License 2.0](https://github.com/ploytoy-org/robin-notes/blob/main/LICENSE)

## 🌈 Markdown 语法示例

### 文本格式

这里测试了**加粗**、*斜体*、~~删除线~~和 `行内代码`。

**组合*格式*，并包含 `代码`。**

==高亮==

### 标题

# 一级标题
## 二级标题
### 三级标题
#### 四级标题
##### 五级标题
###### 六级标题

### 代码块

#### 行内

调试时使用 `console.log('Hello')`。

#### 块级

```rust
fn hello() -> &'static str {
    "Hello Robin Notes!"
}
```

### 引用块

> 这是一个引用块。
>> 嵌套引用块。

### 链接

[GitHub](https://github.com/ploytoy-org/robin-notes)

[带标题的链接](https://github.com/ploytoy-org/robin-notes "Robin Notes")

### 列表

#### 无序列表

- 项目 1
- 项目 2
    - 嵌套项目 2.1
    - 嵌套项目 2.2
        - 嵌套项目 2.2.1
        - 嵌套项目 2.2.2

#### 有序列表

1. 第一项
2. 第二项
    1. 嵌套有序 2.1
    2. 嵌套有序 2.2

### 任务列表

- [x] 已完成任务
    - [x] 嵌套完成任务
- [ ] 未完成任务
    - [ ] 嵌套未完成任务

### 图片

![Image](assets/images/icon.png)

### 表格

| 姓名 | 年龄 | 城市 |
| --- | --- | --- |
| Alice | 24 | London |
| Bob | 29 | Paris |

### 分隔线

---
