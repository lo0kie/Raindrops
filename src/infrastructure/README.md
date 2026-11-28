# Infrastructure 层（基础设施层）

框架与 IO 的具体实现，实现 domain 层定义的接口。

| 子目录   | 职责                                       |
| -------- | ------------------------------------------ |
| `tauri/` | Tauri IPC 封装：调用 Rust 侧命令、监听事件 |

依赖规则：可依赖 domain（实现其接口）和 application；**不被** domain 依赖。
具体实现只通过 `src/composition/` 注入，presentation 不直接引用本层。
