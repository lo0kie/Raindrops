# Application 层（应用层）

用例编排层：把领域对象组装成具体业务流程，**不实现业务规则本身**。

| 子目录      | 职责                                           |
| ----------- | ---------------------------------------------- |
| `use-case/` | 用例：一个完整的用户操作（如“添加剪贴板条目”） |

依赖规则：可依赖 domain；**不依赖** infrastructure、presentation。
仓储等外部依赖通过接口注入（依赖倒置）。

组合根单独放在 `src/composition/`，负责把 application 用例与 infrastructure 实现装配起来。
