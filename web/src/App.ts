import { EditorPanel } from './components/EditorPanel';
import { OutputPanel } from './components/OutputPanel';
import { ProofPanel } from './components/ProofPanel';
import { StatusBar } from './components/StatusBar';
import { UltronEngine } from './utils/engine';
import { ExampleLibrary } from './utils/examples';

export class App {
  private engine: UltronEngine;
  private editor: EditorPanel;
  private output: OutputPanel;
  private proof: ProofPanel;
  private statusBar: StatusBar;
  private currentMode: 'calculate' | 'prove' | 'simplify' | 'calculus' | 'groebner' | 'natural' = 'calculate';
  private rootEl: HTMLElement | null = null;

  constructor() {
    this.engine = new UltronEngine();
    this.editor = new EditorPanel(this.onEditorChange.bind(this));
    this.output = new OutputPanel();
    this.proof = new ProofPanel();
    this.statusBar = new StatusBar();
  }

  mount(root: HTMLElement) {
    this.rootEl = root;
    root.innerHTML = this.render();
    this.bindElements();
    this.editor.bind(this.rootEl.querySelector('.editor-container')!);
    this.output.bind(this.rootEl.querySelector('.output-container')!);
    this.proof.bind(this.rootEl.querySelector('.proof-container')!);
    this.statusBar.bind(this.rootEl.querySelector('.status-bar')!);
    this.loadExample('quadratic');
  }

  private render(): string {
    return `
      <header class="header">
        <div class="header-left">
          <svg class="logo" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
            <rect width="32" height="32" rx="6" fill="currentColor" opacity="0.1"/>
            <path d="M8 16L14 22L24 10" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>
            <circle cx="16" cy="16" r="6" stroke="currentColor" stroke-width="1.5"/>
          </svg>
          <h1>Ultron</h1>
          <span class="version">v0.1.0</span>
        </div>
        <nav class="mode-tabs" role="tablist">
          <button class="mode-tab active" data-mode="calculate" role="tab" aria-selected="true">Calculate</button>
          <button class="mode-tab" data-mode="simplify" role="tab" aria-selected="false">Simplify</button>
          <button class="mode-tab" data-mode="calculus" role="tab" aria-selected="false">Calculus</button>
          <button class="mode-tab" data-mode="groebner" role="tab" aria-selected="false">Gröbner</button>
          <button class="mode-tab" data-mode="prove" role="tab" aria-selected="false">Prove</button>
          <button class="mode-tab" data-mode="natural" role="tab" aria-selected="false">Natural Language</button>
        </nav>
        <div class="header-right">
          <select class="example-select" id="example-select" aria-label="Load example">
            <option value="">Examples...</option>
          </select>
          <button class="btn btn-secondary" id="clear-btn" title="Clear">Clear</button>
          <button class="btn btn-primary" id="run-btn" title="Run (Ctrl+Enter)">Run</button>
        </div>
      </header>

      <main class="main">
        <div class="panels">
          <section class="panel editor-panel">
            <div class="panel-header">
              <h2>Input</h2>
              <div class="panel-actions">
                <span class="char-count" id="char-count">0 chars</span>
              </div>
            </div>
            <div class="editor-container"></div>
          </section>

          <div class="panel-divider" id="divider" role="separator" aria-orientation="horizontal"></div>

          <section class="panel output-panel">
            <div class="panel-header">
              <h2>Output</h2>
              <div class="panel-actions">
                <select class="output-format" id="output-format" aria-label="Output format">
                  <option value="latex">LaTeX</option>
                  <option value="ascii" selected>ASCII</option>
                  <option value="mathml">MathML</option>
                  <option value="json">JSON</option>
                </select>
                <button class="btn-icon" id="copy-btn" title="Copy output" aria-label="Copy output">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <rect x="9" y="9" width="13" height="13" rx="2"/>
                    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
                  </svg>
                </button>
              </div>
            </div>
            <div class="output-container"></div>
          </section>
        </div>

        <section class="panel proof-panel" id="proof-panel" style="display: none;">
          <div class="panel-header">
            <h2>Proof Steps</h2>
            <div class="panel-actions">
              <button class="btn-icon" id="export-proof-btn" title="Export proof" aria-label="Export proof">
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
                  <polyline points="7 10 12 15 17 10"/>
                  <line x1="12" y1="15" x2="12" y2="3"/>
                </svg>
              </button>
            </div>
          </div>
          <div class="proof-container"></div>
        </section>
      </main>

      <footer class="status-bar"></footer>
    `;
  }

  private bindElements() {
    if (!this.rootEl) return;

    // Mode tabs
    this.rootEl.querySelectorAll('.mode-tab').forEach(tab => {
      tab.addEventListener('click', () => this.setMode(tab.getAttribute('data-mode')!));
    });

    // Example selector
    const exampleSelect = this.rootEl.querySelector('#example-select') as HTMLSelectElement;
    ExampleLibrary.getAll().forEach(ex => {
      const opt = document.createElement('option');
      opt.value = ex.id;
      opt.textContent = ex.name;
      exampleSelect.appendChild(opt);
    });
    exampleSelect.addEventListener('change', (e) => {
      const value = (e.target as HTMLSelectElement).value;
      if (value) this.loadExample(value);
    });

    // Buttons
    this.rootEl.querySelector('#run-btn')?.addEventListener('click', () => this.run());
    this.rootEl.querySelector('#clear-btn')?.addEventListener('click', () => this.clear());
    this.rootEl.querySelector('#copy-btn')?.addEventListener('click', () => this.copyOutput());
    this.rootEl.querySelector('#export-proof-btn')?.addEventListener('click', () => this.exportProof());
    this.rootEl.querySelector('#output-format')?.addEventListener('change', () => this.updateOutputFormat());

    // Keyboard shortcuts
    document.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
        e.preventDefault();
        this.run();
      }
      if (e.key === 'Escape') {
        this.clear();
      }
    });

    // Resizable divider
    this.initResizable();
  }

  private initResizable() {
    const divider = this.rootEl?.querySelector('#divider') as HTMLElement;
    const panels = this.rootEl?.querySelector('.panels') as HTMLElement;
    if (!divider || !panels) return;

    let isDragging = false;
    let startX = 0;
    let startLeftWidth = 0;

    divider.addEventListener('mousedown', (e) => {
      isDragging = true;
      startX = e.clientX;
      const leftPanel = panels.querySelector('.editor-panel') as HTMLElement;
      startLeftWidth = leftPanel.offsetWidth;
      document.body.style.cursor = 'col-resize';
      document.body.style.userSelect = 'none';
      e.preventDefault();
    });

    document.addEventListener('mousemove', (e) => {
      if (!isDragging) return;
      const deltaX = e.clientX - startX;
      const newWidth = Math.max(200, Math.min(panels.offsetWidth - 200, startLeftWidth + deltaX));
      (panels.querySelector('.editor-panel') as HTMLElement).style.flex = `0 0 ${newWidth}px`;
    });

    document.addEventListener('mouseup', () => {
      if (isDragging) {
        isDragging = false;
        document.body.style.cursor = '';
        document.body.style.userSelect = '';
      }
    });
  }

  private setMode(mode: string) {
    this.currentMode = mode as any;
    this.rootEl?.querySelectorAll('.mode-tab').forEach(tab => {
      const isActive = tab.getAttribute('data-mode') === mode;
      tab.classList.toggle('active', isActive);
      tab.setAttribute('aria-selected', isActive.toString());
    });

    // Show/hide proof panel
    const proofPanel = this.rootEl?.querySelector('#proof-panel') as HTMLElement;
    if (proofPanel) {
      proofPanel.style.display = mode === 'prove' ? 'block' : 'none';
    }

    // Update editor placeholder
    this.editor.setPlaceholder(this.getPlaceholderForMode(mode));
    this.statusBar.setMode(mode);
  }

  private getPlaceholderForMode(mode: string): string {
    switch (mode) {
      case 'calculate': return 'Enter an expression (e.g., 2 + 2, sin(pi/2), x^2 + 2*x + 1)';
      case 'simplify': return 'Enter expression to simplify (e.g., (x+1)^2 - (x-1)^2, sin(x)^2 + cos(x)^2)';
      case 'calculus': return 'Enter expression for differentiation/integration (e.g., d/dx sin(x^2), ∫ x*e^x dx)';
      case 'groebner': return 'Enter polynomials (one per line) and variables (comma-separated)';
      case 'prove': return 'Enter goal and tactic script (see examples)';
      case 'natural': return 'Ask in English (e.g., "differentiate x squared", "integrate x e^x from 0 to 1", "prove (x+y)^2 = x^2+2xy+y^2")';
      default: return 'Enter expression...';
    }
  }

  private async loadExample(id: string) {
    const example = ExampleLibrary.get(id);
    if (!example) return;

    this.editor.setValue(example.input);
    if (example.mode) this.setMode(example.mode);
    this.statusBar.setMessage(`Loaded: ${example.name}`);
  }

  private async run() {
    const input = this.editor.getValue().trim();
    if (!input) return;

    this.statusBar.setStatus('running', 'Computing...');
    this.runBtnLoading(true);

    try {
      let result: any;
      switch (this.currentMode) {
        case 'calculate':
          result = await this.engine.calculate(input);
          break;
        case 'simplify':
          result = await this.engine.simplify(input);
          break;
        case 'calculus':
          result = await this.engine.calculus(input);
          break;
        case 'groebner':
          result = await this.engine.groebner(input);
          break;
        case 'prove':
          result = await this.engine.prove(input);
          if (result.steps) {
            this.proof.renderSteps(result.steps);
            const proofPanel = this.rootEl?.querySelector('#proof-panel') as HTMLElement;
            if (proofPanel) proofPanel.style.display = 'block';
          }
          break;
        case 'natural':
          result = await this.engine.naturalLanguage(input);
          if (result.router_result) {
            this.statusBar.setMessage(`Via ${result.router_result.selected_handler} (${(result.router_result.confidence * 100).toFixed(0)}%)`, 3000);
          }
          break;
      }

      this.output.render(result, this.getOutputFormat());
      this.statusBar.setStatus('success', 'Done');
    } catch (error) {
      this.output.renderError(error instanceof Error ? error.message : 'Unknown error');
      this.statusBar.setStatus('error', error instanceof Error ? error.message : 'Error');
    } finally {
      this.runBtnLoading(false);
    }
  }

  private getOutputFormat(): string {
    return (this.rootEl?.querySelector('#output-format') as HTMLSelectElement)?.value || 'ascii';
  }

  private updateOutputFormat() {
    const lastResult = this.output.getLastResult();
    if (lastResult) {
      this.output.render(lastResult, this.getOutputFormat());
    }
  }

  private clear() {
    this.editor.setValue('');
    this.output.clear();
    this.proof.clear();
    this.statusBar.setStatus('idle', 'Ready');
  }

  private copyOutput() {
    const text = this.output.getText();
    if (text) {
      navigator.clipboard.writeText(text);
      this.statusBar.setMessage('Copied to clipboard', 2000);
    }
  }

  private exportProof() {
    const proof = this.proof.getProofData();
    if (proof) {
      const blob = new Blob([JSON.stringify(proof, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `ultron-proof-${Date.now()}.json`;
      a.click();
      URL.revokeObjectURL(url);
      this.statusBar.setMessage('Proof exported', 2000);
    }
  }

  private runBtnLoading(loading: boolean) {
    const btn = this.rootEl?.querySelector('#run-btn') as HTMLButtonElement;
    if (btn) {
      btn.disabled = loading;
      btn.textContent = loading ? 'Running...' : 'Run';
    }
  }

  private onEditorChange(value: string) {
    // Debounced auto-complete or validation could go here
  }
}