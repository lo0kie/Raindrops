// Raindrops ESLint 扁平配置（ESLint 10）
// 分层边界交给 scripts/check-boundaries.mjs（覆盖 TS/Vue 与 Rust），
// 这里只管代码质量、冗余写法收敛与 Vue 约定；排版由 Prettier 独占。
import eslint from '@eslint/js';
import { defineConfig } from 'eslint/config';
import prettier from 'eslint-config-prettier/flat';
import vue from 'eslint-plugin-vue';
import globals from 'globals';
import tseslint from 'typescript-eslint';

// ESLint 10 的 defineConfig 已覆盖 tseslint.config 的扁平配置能力，
// 后者已标记弃用（ts(6387)）。
export default defineConfig(
  {
    ignores: ['dist/**', 'node_modules/**', 'src-tauri/**', 'shared/**', '.tauri/**', '*.log'],
  },
  eslint.configs.recommended,
  ...tseslint.configs.recommended,
  ...vue.configs['flat/recommended'],
  {
    files: ['src/**/*.{ts,tsx,vue}'],
    languageOptions: {
      globals: { ...globals.browser },
      parserOptions: {
        parser: tseslint.parser,
      },
    },
    rules: {
      // 全量类型检查由 vue-tsc 负责；no-undef 不做类型分析，会把 .vue 里的
      // DOM 类型别名（Record / CanvasImageSource 等）误判为未定义。
      'no-undef': 'off',
      // `_` 前缀表示有意声明但不使用（如解构剔除字段后的 rest）。
      '@typescript-eslint/no-unused-vars': [
        'error',
        { varsIgnorePattern: '^_', argsIgnorePattern: '^_', caughtErrorsIgnorePattern: '^_' },
      ],
      '@typescript-eslint/no-explicit-any': 'warn',
      // tsconfig 开了 verbatimModuleSyntax，类型导入必须显式写 type。
      '@typescript-eslint/consistent-type-imports': ['error', { prefer: 'type-imports' }],
      'arrow-body-style': ['error', 'as-needed'],

      // ---- 冗余写法收敛（均可 --fix）----
      'object-shorthand': 'error',
      'no-useless-return': 'error',
      'no-else-return': 'error',
      'no-lonely-if': 'error',
      'no-unneeded-ternary': ['error', { defaultAssignment: false }],
      'operator-assignment': 'error',
      'logical-assignment-operators': 'error',
      'no-useless-rename': 'error',
      'no-useless-computed-key': 'error',
      'prefer-const': 'error',
      'prefer-template': 'error',
      'prefer-object-spread': 'error',
      'prefer-exponentiation-operator': 'error',
      'prefer-arrow-callback': 'error',

      // tsconfig 开了 noPropertyAccessFromIndexSignature，索引签名属性必须写 obj['a']；
      // 纯语法的 dot-notation 会强制改回点号，产出编译不过的代码。
      'dot-notation': 'off',

      'no-console': ['warn', { allow: ['warn', 'error'] }],
      'no-debugger': 'error',
      'unicode-bom': ['error', 'never'],

      // ---- Vue 约定 ----
      'vue/multi-word-component-names': 'off',
      'vue/no-mutating-props': 'error',
      // Vue 3.5 解构默认值会让该规则误报可选 prop。
      'vue/require-default-prop': 'off',
      'vue/v-bind-style': ['error', 'shorthand', { sameNameShorthand: 'always' }],
      'vue/prefer-true-attribute-shorthand': 'error',
      'vue/v-on-style': ['error', 'shorthand'],
      'vue/v-slot-style': ['error', 'shorthand'],
      'vue/no-useless-v-bind': 'error',
      'vue/prefer-import-from-vue': 'error',
      'vue/define-emits-declaration': ['error', 'type-based'],
      'vue/define-props-declaration': ['error', 'type-based'],
      'vue/define-macros-order': [
        'error',
        { order: ['defineOptions', 'defineModel', 'defineProps', 'defineEmits', 'defineSlots'] },
      ],
      'vue/component-name-in-template-casing': ['error', 'PascalCase'],
      // 项目 SFC 统一 script 在前、template 在后。
      'vue/block-order': ['error', { order: ['script', 'template', 'style'] }],
      // 属性顺序没有 Prettier 插件接管，纯顺序偏好不值得制造大量 diff。
      'vue/attributes-order': 'off',
    },
  },
  {
    // Vue SFC 模块声明中组件实例类型只能是 any，实际类型检查由 vue-tsc 接管。
    files: ['src/vite-env.d.ts'],
    rules: { '@typescript-eslint/no-explicit-any': 'off' },
  },
  {
    // Node 侧工装脚本与配置：globals 收窄，避免污染浏览器代码作用域。
    files: ['**/*.{cjs,mjs,js}', 'scripts/**/*.ts', '*.config.{ts,js,mjs}'],
    languageOptions: { globals: { ...globals.node } },
    rules: { 'no-console': 'off' },
  },
  {
    // CommonJS 工装脚本必须用 require，关闭 TS 的 ESM 导入约束。
    files: ['**/*.cjs'],
    rules: { '@typescript-eslint/no-require-imports': 'off' },
  },
  // 必须靠后：关闭与 Prettier 排版冲突的规则，让 Prettier 独占格式化。
  prettier,
  {
    // curly 被 eslint-config-prettier 置为 off，需在其后重新声明。
    files: ['src/**/*.{ts,vue}'],
    rules: { curly: ['error', 'multi'] },
  }
);
