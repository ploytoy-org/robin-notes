---
name: using-superpowers
description: 在 Robin Notes 开始开发、调试、审查或验证时选择项目级工作流。
license: MIT
---

> 遵守项目 .agents/AGENTS.md。仅在用户明确要求时执行指定的 Git 操作，默认只读写项目文件并运行已检查的测试。

# Superpowers 中文版 · 项目流程

先确认用户意图、现有决定和项目规则。按任务读取下列同级目录的 SKILL.md，并简短说明使用的技能。优先使用用户指定的流程，流程技能先于具体实现技能。

- 新功能有待决设计时先用 brainstorming。已确认的选择直接沿用。
- 多步骤实现先用 writing-plans，再用 executing-plans。只要求方案时交付方案。
- 改变行为时用 test-driven-development。遇到异常用 systematic-debugging 追查根因。
- 需要检查实现时用 requesting-code-review。收到反馈时用 receiving-code-review。
- 声称完成前用 verification-before-completion 核实结果，报告真实的验证范围。

以本项目文件为准，不自动安装或调用外部工作流。
