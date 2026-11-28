# Composition 层（组合根）

唯一把 application 用例与 infrastructure 实现绑定在一起的地方。

| 文件           | 职责                                                |
| -------------- | --------------------------------------------------- |
| `bootstrap.ts` | 创建仓储实现、装配用例，并暴露 `appEvents` 语义事件 |

依赖规则：可同时依赖 application 与 infrastructure；不被 application 依赖。
presentation 只从这里获取已装配的用例，避免反向依赖。
