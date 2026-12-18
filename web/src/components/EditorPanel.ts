export class EditorPanel {
  private container: HTMLElement | null = null;
  private textarea: HTMLTextAreaElement | null = null;
  private onChange: (value: string) => void;
  private debounceTimer: number | null = null;

  constructor(onChange: (value: string) => void) {
    this.onChange = onChange;
  }

  bind(container: HTMLElement) {
    this.container = container;
    container.innerHTML = this.render();
    this.textarea = container.querySelector('textarea')!;
    this.bindEvents();
    this.updateCharCount();
  }

  private render(): string {
    return `
      <div class="editor-wrapper">
        <textarea
          class="editor-textarea"
          id="editor-textarea"
          spellcheck="false"
          placeholder="Enter expression..."
          aria-label="Mathematical expression input"
        ></textarea>
        <div class="editor-hints" id="editor-hints">
          <kbd>Ctrl</kbd>+<kbd>Enter</kbd> to run • <kbd>Esc</kbd> to clear
        </div>
      </div>
    `;
  }

  private bindEvents() {
    if (!this.textarea) return;

    this.textarea.addEventListener('input', () => {
      this.updateCharCount();
      this.debouncedChange();
    });

    this.textarea.addEventListener('keydown', (e) => {
      // Tab support
      if (e.key === 'Tab') {
        e.preventDefault();
        const start = this.textarea!.selectionStart;
        const end = this.textarea!.selectionEnd;
        this.textarea!.value = this.textarea!.value.substring(0, start) + '  ' + this.textarea!.value.substring(end);
        this.textarea!.selectionStart = this.textarea!.selectionEnd = start + 2;
        this.debouncedChange();
      }
    });
  }

  private debouncedChange() {
    if (this.debounceTimer) clearTimeout(this.debounceTimer);
    this.debounceTimer = window.setTimeout(() => {
      this.onChange(this.getValue());
    }, 150);
  }

  private updateCharCount() {
    const count = this.textarea?.value.length || 0;
    const countEl = document.getElementById('char-count');
    if (countEl) countEl.textContent = `${count} char${count !== 1 ? 's' : ''}`;
  }

  getValue(): string {
    return this.textarea?.value || '';
  }

  setValue(value: string) {
    if (this.textarea) {
      this.textarea.value = value;
      this.updateCharCount();
      this.onChange(value);
    }
  }

  setPlaceholder(placeholder: string) {
    if (this.textarea) {
      this.textarea.placeholder = placeholder;
    }
  }

  focus() {
    this.textarea?.focus();
  }
}