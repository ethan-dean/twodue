import js from '@eslint/js';
import globals from 'globals';
import tseslint from 'typescript-eslint';
import prettierConfig from 'eslint-config-prettier';
import { defineConfig, globalIgnores } from 'eslint/config';

export default defineConfig([
  globalIgnores(['dist']),
  {
    files: ['**/*.ts'],
    extends: [js.configs.recommended, tseslint.configs.recommended, prettierConfig],
    languageOptions: {
      ecmaVersion: 2020,
      globals: globals.browser,
    },
    rules: {
      'max-len': ['error', { code: 100 }],
      'max-lines-per-function': ['error', 70],
      'no-restricted-syntax': [
        'error',
        {
          selector:
            'MemberExpression[property.name=/^(innerHTML|outerHTML|insertAdjacentHTML|' +
            'setHTMLUnsafe|createContextualFragment)$/]',
          message: 'Text is never parsed as HTML.',
        },
        {
          selector: 'MemberExpression[object.name="document"][property.name=/^write(ln)?$/]',
          message: 'Text is never parsed as HTML.',
        },
        { selector: 'NewExpression[callee.name="DOMParser"]', message: 'HTML is never parsed.' },
      ],
    },
  },
  {
    files: ['src/icons/shapes.ts'],
    rules: { 'max-len': 'off' },
  },
]);
