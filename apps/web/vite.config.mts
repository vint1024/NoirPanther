import { fileURLToPath } from 'node:url'
import { constants as zlibConstants } from 'node:zlib'

import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { compression, defineAlgorithm } from 'vite-plugin-compression2'
import { VitePWA } from 'vite-plugin-pwa'
import reactFallbackThrottlePlugin from 'vite-plugin-react-fallback-throttle'
import tsconfigPaths from 'vite-plugin-tsconfig-paths'

// https://www.npmjs.com/package/vite-plugin-node-polyfills
import { name, version } from './package.json'

// https://vitejs.dev/config/
export default defineConfig({
	base: './',
	build: {
		assetsDir: './assets',
		manifest: true,
		outDir: '../dist',
		emptyOutDir: true,
		rollupOptions: {
			output: {
				manualChunks(id) {
					const path = id.replaceAll('\\', '/')
					// Our i18n package is a workspace source, not a dependency — but it pulls in
					// i18next and date-fns locales, so it belongs with them (see vendor-react below)
					if (/packages[\\/]i18n[\\/]/.test(path)) {
						return 'vendor-react'
					}
					if (!path.includes('/node_modules/')) {
						return
					}

					if (path.includes('/node_modules/lucide-react/')) {
						return 'vendor-lucide'
					}
					if (path.includes('/node_modules/@tanstack/')) {
						return 'vendor-tanstack'
					}
					if (path.includes('/node_modules/lodash/')) {
						return 'vendor-lodash'
					}
					if (path.includes('/node_modules/framer-motion/')) {
						return 'vendor-framer'
					}
					if (path.includes('/node_modules/overlayscrollbars/')) {
						return 'vendor-overlayscrollbars'
					}
					// NoirPanther: react, the router, i18next (+ our i18n package) and date-fns
					// must land in ONE chunk. Split apart, rolldown put date-fns' en-US locale
					// in its own chunk that imported a CJS-interop helper from the react chunk
					// while the react chunk imported the locale — a circular chunk graph that
					// left the helper undefined and broke app start-up (blank splash).
					// Detector: .build-logs/chunk_cycles.py
					if (
						/\/node_modules\/(react|react-dom|scheduler|use-sync-external-store|react-i18next|i18next|date-fns|react-router|@remix-run)\//.test(
							path,
						)
					) {
						return 'vendor-react'
					}
				},
			},
		},
	},
	resolve: {
		alias: {
			'@/': fileURLToPath(new URL('../../packages/browser/src/', import.meta.url)),
		},
	},
	clearScreen: false,
	define: {
		pkgJson: { name, version },
	},
	plugins: [
		tailwindcss(),
		react({ compiler: true }),

		tsconfigPaths({ tsConfigPath: ['tsconfig.json', '../../packages/browser/tsconfig.json'] }),
		compression({
			include: [/\.(js|mjs|json|css|html|svg|xml|wasm)$/i],
			exclude: [/\.(png|jpe?g|gif|webp|avif|woff2?|mp4|webm)$/i],
			threshold: 1024,
			algorithms: [
				defineAlgorithm('gzip', { level: 9 }),
				defineAlgorithm('brotliCompress', {
					params: {
						[zlibConstants.BROTLI_PARAM_QUALITY]: 11,
					},
				}),
			],
		}),
		VitePWA({
			// Register at runtime so the worker URL and scope follow the configured base path.
			injectRegister: null,
			// 'prompt' (without an actual prompt): a new service worker installs and WAITS, so the
			// running page keeps its own (still cached) assets and is never reloaded mid-session.
			// The update takes over on the next launch — iOS kills the home-screen app daily anyway.
			// 'autoUpdate' reloaded the page seconds after each deploy, right in the middle of use.
			registerType: 'prompt',
			devOptions: {
				enabled: false,
			},
			workbox: {
				inlineWorkboxRuntime: true,
				navigateFallbackDenylist: [
					/\/api(?:\/|$)/,
					/\/opds(?:\/|$)/,
					/\/kobo(?:\/|$)/,
					/\/koreader(?:\/|$)/,
				],
				maximumFileSizeToCacheInBytes: 6 * 1024 * 1024, // 6MB
			},
			outDir: '../dist',
			base: './',
			// TODO(pwa): Add more manifest definitions for better overall experience
			manifest: {
				// NoirPanther: the id stays 'stump' so home-screen installs keep their identity; scope
				// and start_url are upstream's (relative to the manifest, so sub-paths work)
				id: 'stump',
				scope: '../',
				start_url: '../',
				name: 'NoirPanther',
				short_name: 'NoirPanther',
				description: 'NoirPanther book server',
				theme_color: '#0b0a10',
				background_color: '#0b0a10',
				icons: [
					{
						src: './favicon-16x16.png',
						sizes: '16x16',
						type: 'image/png',
					},
					{
						src: './favicon-192x192.png',
						sizes: '192x192',
						type: 'image/png',
					},
					{
						src: './favicon-512x512.png',
						sizes: '512x512',
						type: 'image/png',
						purpose: 'any maskable',
					},
				],
			},
			// upstream (0.1.16) serves it from /assets (its own route, `spa.rs`); the icons above and
			// scope/start_url are relative to that location
			manifestFilename: 'assets/manifest.webmanifest',
		}),
		reactFallbackThrottlePlugin(),
	],
	publicDir: '../../../packages/browser/public',
	root: 'src',
	server: {
		port: 3000,
	},
})
