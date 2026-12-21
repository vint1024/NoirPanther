import React from 'react'
import { createRoot } from 'react-dom/client'

import App from './App'

function registerServiceWorkerWhenIdle() {
	if (!import.meta.env.PROD || !('serviceWorker' in navigator)) return

	// NoirPanther: registered by hand as upstream does now (the worker URL and scope follow the
	// base path), but without upstream's reload on `controllerchange` — a newer build installs and
	// waits, and takes over on the next cold start; the page is never reloaded mid-session (see
	// registerType in vite.config.mts)
	const doRegister = () => {
		const scope = new URL('./', document.baseURI)
		navigator.serviceWorker
			.register(new URL('sw.js', scope), { scope: scope.pathname })
			.catch((error) => {
				console.error('Failed to register service worker', error)
			})
	}

	if (document.readyState === 'complete') {
		// oxlint-disable-next-line no-unused-expressions
		'requestIdleCallback' in globalThis
			? globalThis.requestIdleCallback(doRegister)
			: globalThis.setTimeout(doRegister, 0)
		return
	}

	globalThis.addEventListener(
		'load',
		() => {
			// oxlint-disable-next-line no-unused-expressions
			'requestIdleCallback' in globalThis
				? globalThis.requestIdleCallback(doRegister)
				: globalThis.setTimeout(doRegister, 0)
		},
		{ once: true },
	)
}

const rootElement = document.getElementById('root')

if (!rootElement) {
	throw new Error('Root element not found')
}

const root = createRoot(rootElement)
root.render(
	<React.StrictMode>
		<App />
	</React.StrictMode>,
)

registerServiceWorkerWhenIdle()
