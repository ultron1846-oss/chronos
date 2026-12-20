export class StatusBar {
  private container: HTMLElement | null = null;
  private messageTimer: number | null = null;

  bind(container: HTMLElement) {
    this.container = container;
    container.innerHTML = this.render();
  }

  setThemeToggleHandler(handler: () => void) {
    const btn = this.container?.querySelector('#theme-toggle');
    btn?.addEventListener('click', handler);
  }

  private render(): string {
    return `
      <div class="status-bar-content">
        <div class="status-left">
          <span class="status-indicator" id="status-indicator">
            <span class="status-dot"></span>
            <span class="status-text">Ready</span>
          </span>
          <span class="status-mode" id="status-mode">Calculate</span>
        </div>
        <div class="status-center">
          <span class="status-message" id="status-message"></span>
        </div>
        <div class="status-right">
          <span class="status-info" id="status-wasm">WASM: Loading...</span>
          <span class="status-info" id="status-perf"></span>
          <button class="btn-icon theme-toggle" id="theme-toggle" title="Toggle theme (Ctrl+Shift+T)" aria-label="Toggle dark/light theme">
            <svg class="moon-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>
            </svg>
            <svg class="sun-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="5"/>
              <line x1="12" y1="1" x2="12" y2="3"/>
              <line x1="12" y1="21" x2="12" y2="23"/>
              <line x1="4.22" y1="4.22" x2="5.64" y2="5.64"/>
              <line x1="18.36" y1="18.36" x2="19.78" y2="19.78"/>
              <line x1="1" y1="12" x2="3" y2="12"/>
              <line x1="21" y1="12" x2="23" y2="12"/>
              <line x1="4.22" y1="19.78" x2="5.64" y2="18.36"/>
              <line x1="18.36" y1="5.64" x2="19.78" y2="4.22"/>
            </svg>
          </button>
        </div>
      </div>
    `;
  }

  setStatus(status: 'idle' | 'running' | 'success' | 'error', message: string) {
    const indicator = this.container?.querySelector('#status-indicator');
    const text = indicator?.querySelector('.status-text');

    if (indicator) {
      indicator.className = 'status-indicator';
      indicator.classList.add(`status-${status}`);
    }

    if (text) {
      text.textContent = message;
    }
  }

  setMode(mode: string) {
    const modeEl = this.container?.querySelector('#status-mode');
    if (modeEl) {
      modeEl.textContent = mode.charAt(0).toUpperCase() + mode.slice(1);
    }
  }

  setMessage(message: string, duration = 3000) {
    const msgEl = this.container?.querySelector('#status-message');
    if (msgEl) {
      msgEl.textContent = message;
      msgEl.classList.add('visible');
    }

    if (this.messageTimer) clearTimeout(this.messageTimer);
    this.messageTimer = window.setTimeout(() => {
      if (msgEl) msgEl.classList.remove('visible');
    }, duration);
  }

  setWasmStatus(loaded: boolean, size?: number) {
    const wasmEl = this.container?.querySelector('#status-wasm');
    if (wasmEl) {
      if (loaded) {
        wasmEl.textContent = `WASM: Loaded${size ? ` (${(size / 1024).toFixed(1)} KB)` : ''}`;
        wasmEl.classList.add('success');
      } else {
        wasmEl.textContent = 'WASM: Not loaded';
        wasmEl.classList.remove('success');
      }
    }
  }

  setPerformance(timeMs: number, memoryMb?: number) {
    const perfEl = this.container?.querySelector('#status-perf');
    if (perfEl) {
      perfEl.textContent = `${timeMs.toFixed(1)} ms${memoryMb ? ` • ${memoryMb.toFixed(1)} MB` : ''}`;
    }
  }
}