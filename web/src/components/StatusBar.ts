export class StatusBar {
  private container: HTMLElement | null = null;
  private messageTimer: number | null = null;

  bind(container: HTMLElement) {
    this.container = container;
    container.innerHTML = this.render();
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
        </div>
      </div>
    `;
  }

  setStatus(status: 'idle' | 'running' | 'success' | 'error', message: string) {
    const indicator = this.container?.querySelector('#status-indicator');
    const dot = indicator?.querySelector('.status-dot');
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