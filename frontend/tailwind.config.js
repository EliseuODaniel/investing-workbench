/** @type {import('tailwindcss').Config} */
export default {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  darkMode: 'class',
  theme: {
    extend: {
      fontFamily: {
        sans: ['Inter', '-apple-system', 'BlinkMacSystemFont', 'SF Pro Text', 'Segoe UI', 'system-ui', 'sans-serif'],
        mono: ['JetBrains Mono', 'SF Mono', 'ui-monospace', 'SFMono-Regular', 'Menlo', 'monospace'],
      },
      colors: {
        surface: {
          bg: 'var(--bg)',
          elevated: 'var(--bg-elevated)',
          base: 'var(--surface)',
          subtle: 'var(--surface-2)',
          strong: 'var(--surface-3)',
        },
        ink: {
          primary: 'var(--text)',
          soft: 'var(--text-soft)',
          muted: 'var(--muted)',
        },
        accent: {
          DEFAULT: 'var(--accent)',
          hover: 'var(--accent-hover)',
        },
        primary: {
          50: '#eff6ff',
          100: '#dbeafe',
          200: '#bfdbfe',
          300: '#93c5fd',
          400: '#60a5fa',
          500: '#0a84ff',
          600: '#0071e3',
          700: '#0b5ed7',
          800: '#094db3',
          900: '#1e3a8a',
        },
        success: {
          50: '#f0fdf4',
          100: '#dcfce7',
          500: '#30d158',
          600: '#248a3d',
          700: '#1b7433',
          800: '#166534',
        },
        danger: {
          50: '#fef2f2',
          100: '#fee2e2',
          500: '#ff453a',
          600: '#d70015',
          700: '#b81424',
          800: '#991b1b',
        },
        gray: {
          50: '#f5f5f7',
          100: '#ececf0',
          200: '#dcdfe5',
          300: '#c7ccd4',
          400: '#9a9aa2',
          500: '#6e6e77',
          600: '#4a4e57',
          700: '#2c2c34',
          800: '#18181e',
          900: '#121216',
          950: '#09090b',
        }
      }
    },
  },
  plugins: [],
}
