# Presentation 层（表现层）

UI 层：Vue 组件、视图、组合式函数，负责展示与用户交互。

| 子目录        | 职责                                   |
| ------------- | -------------------------------------- |
| `components/` | 可复用 UI 组件（自绘标题栏、列表项等） |
| `views/`      | 页面级视图                             |
| `stores/`     | UI 状态与用例编排                      |

依赖规则：可依赖 application 用例，并通过 `src/composition/` 获取已装配的用例；
不直接依赖 infrastructure；不写业务规则（规则属于 domain）。
