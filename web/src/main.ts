import './styles/main.css';
import { App } from './App';
import { initWasm } from './utils/wasm';

// Initialize WASM and mount app
async function bootstrap() {
  const loadingOverlay = document.getElementById('loading-overlay');

  try {
    await initWasm();
    loadingOverlay?.classList.add('hidden');

    // Small delay for smooth transition
    setTimeout(() => {
      loadingOverlay?.remove();
    }, 300);

    const app = new App();
    app.mount(document.getElementById('app')!);
  } catch (error) {
    console.error('Failed to initialize Chronos:', error);
    loadingOverlay!.innerHTML = `
      <div style="text-align: center; color: var(--accent-error);">
        <h2>Failed to Load</h2>
        <p>${error instanceof Error ? error.message : 'Unknown error'}</p>
        <p style="font-size: 0.875rem; color: var(--fg-muted); margin-top: 1rem;">
          Make sure to run <code>npm run wasm:build</code> first
        </p>
      </div>
    `;
  }
}

bootstrap();