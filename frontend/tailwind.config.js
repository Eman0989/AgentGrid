/** @type {import('tailwindcss').Config} */
export default {
  content: [
    './index.html',
    './src/**/*.{js,ts,jsx,tsx}',
  ],

  theme: {
    extend: {
      colors: {
        graphite: {
          950: '#060505',
          900: '#141210',
          850: '#1B1815',
        },

        bone: {
          100: '#E8E2D5',
          300: '#B7AFA1',
          500: '#948D82',
        },

        gunmetal: {
          500: '#4A453E',
          700: '#302C27',
        },

        rust: {
          500: '#B7410E',
          600: '#96360C',
          700: '#762B0B',
        },

        oxide: {
          600: '#5C2A1E',
        },
      },

      fontFamily: {
        display: [
          '"Space Grotesk"',
          'Arial',
          'sans-serif',
        ],

        mono: [
          '"IBM Plex Mono"',
          'Menlo',
          'Monaco',
          'Consolas',
          'monospace',
        ],

        sans: [
          '"Space Grotesk"',
          'Arial',
          'sans-serif',
        ],
      },
    },
  },

  plugins: [],
}