export class EditorPanel {
  private container: HTMLElement | null = null;
  private textarea: HTMLTextAreaElement | null = null;
  private lineNumbersEl: HTMLElement | null = null;
  private onChange: (value: string) => void;
  private debounceTimer: number | null = null;
  private showLineNumbers: boolean = false;
  private bracketPairs: Map<string, string> = new Map([
    ['(', ')'],
    ['[', ']'],
    ['{', '}'],
    ['<', '>'],
    ['"', '"'],
    ["'", "'"],
    ['`', '`'],
  ]);

  constructor(onChange: (value: string) => void) {
    this.onChange = onChange;
    this.showLineNumbers = localStorage.getItem('editor-line-numbers') === 'true';
  }

  bind(container: HTMLElement) {
    this.container = container;
    container.innerHTML = this.render();
    this.textarea = container.querySelector('textarea')!;
    this.lineNumbersEl = container.querySelector('.editor-line-numbers')!;
    this.bindEvents();
    this.updateCharCount();
    this.updateLineNumbers();
    this.toggleLineNumbers(this.showLineNumbers);
  }

  private render(): string {
    return `
      <div class="editor-wrapper${this.showLineNumbers ? ' with-line-numbers' : ''}">
        <div class="editor-line-numbers${this.showLineNumbers ? ' visible' : ''}" id="editor-line-numbers" aria-hidden="true"></div>
        <textarea
          class="editor-textarea"
          id="editor-textarea"
          spellcheck="false"
          placeholder="Enter expression..."
          aria-label="Mathematical expression input"
        ></textarea>
        <div class="editor-hints" id="editor-hints">
          <kbd>Ctrl</kbd>+<kbd>Enter</kbd> to run • <kbd>Esc</kbd> to clear • <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>L</kbd> line numbers
        </div>
      </div>
    `;
  }

  private bindEvents() {
    if (!this.textarea) return;

    this.textarea.addEventListener('input', () => {
      this.updateCharCount();
      this.updateLineNumbers();
      this.handleBracketMatching();
      this.debouncedChange();
    });

    this.textarea.addEventListener('keydown', (e) => this.handleKeydown(e));
    this.textarea.addEventListener('scroll', () => this.syncLineNumbersScroll());

    // Click on line numbers gutter to focus
    this.lineNumbersEl?.addEventListener('click', () => this.textarea?.focus());
  }

  private handleKeydown(e: KeyboardEvent) {
    const textarea = this.textarea!;
    const start = textarea.selectionStart;
    const end = textarea.selectionEnd;
    const value = textarea.value;

    // Tab support
    if (e.key === 'Tab') {
      e.preventDefault();
      if (start === end) {
        // Insert 2 spaces at cursor
        textarea.value = value.substring(0, start) + '  ' + value.substring(end);
        textarea.selectionStart = textarea.selectionEnd = start + 2;
      } else {
        // Indent selected lines
        this.indentSelection(start, end, true);
      }
      this.debouncedChange();
      this.updateLineNumbers();
      return;
    }

    // Shift+Tab to unindent
    if (e.key === 'Tab' && e.shiftKey) {
      e.preventDefault();
      this.indentSelection(start, end, false);
      this.debouncedChange();
      this.updateLineNumbers();
      return;
    }

    // Auto-indent on Enter
    if (e.key === 'Enter') {
      e.preventDefault();
      const indent = this.getIndentForNewLine(value, start);
      textarea.value = value.substring(0, start) + '\n' + indent + value.substring(end);
      textarea.selectionStart = textarea.selectionEnd = start + 1 + indent.length;
      this.debouncedChange();
      this.updateLineNumbers();
      return;
    }

    // Auto-close brackets
    if (this.bracketPairs.has(e.key)) {
      const closing = this.bracketPairs.get(e.key)!;
      if (start === end) {
        // Check if next char is already the closing bracket
        if (value[start] === closing) {
          e.preventDefault();
          textarea.selectionStart = textarea.selectionEnd = start + 1;
        } else {
          e.preventDefault();
          textarea.value = value.substring(0, start) + e.key + closing + value.substring(end);
          textarea.selectionStart = textarea.selectionEnd = start + 1;
        }
        this.debouncedChange();
        this.updateLineNumbers();
        return;
      }
    }

    // Handle closing bracket typed over existing
    if (e.key === ')' || e.key === ']' || e.key === '}' || e.key === '>' || e.key === '"' || e.key === "'" || e.key === '`') {
      if (start === end && value[start] === e.key) {
        e.preventDefault();
        textarea.selectionStart = textarea.selectionEnd = start + 1;
        return;
      }
    }

    // Ctrl/Cmd+Shift+L toggle line numbers
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === 'L') {
      e.preventDefault();
      this.toggleLineNumbers(!this.showLineNumbers);
      return;
    }

    // Ctrl/Cmd+/ for shortcuts (handled at app level)
  }

  private indentSelection(start: number, end: number, indent: boolean) {
    const textarea = this.textarea!;
    const value = textarea.value;

    // Find line boundaries
    let lineStart = value.lastIndexOf('\n', start - 1) + 1;
    let lineEnd = value.indexOf('\n', end);
    if (lineEnd === -1) lineEnd = value.length;

    const beforeSelection = value.substring(0, lineStart);
    const selection = value.substring(lineStart, lineEnd);
    const afterSelection = value.substring(lineEnd);

    let newSelection = selection;
    if (indent) {
      newSelection = selection.split('\n').map(line => '  ' + line).join('\n');
    } else {
      newSelection = selection.split('\n').map(line => line.startsWith('  ') ? line.substring(2) : line).join('\n');
    }

    textarea.value = beforeSelection + newSelection + afterSelection;

    // Adjust selection
    const newStart = lineStart;
    const newEnd = lineStart + newSelection.length;
    textarea.selectionStart = newStart;
    textarea.selectionEnd = newEnd;
  }

  private getIndentForNewLine(value: string, cursorPos: number): string {
    // Find the start of the current line
    const lineStart = value.lastIndexOf('\n', cursorPos - 1) + 1;
    const currentLine = value.substring(lineStart, cursorPos);

    // Match leading whitespace
    const match = currentLine.match(/^(\s*)/);
    let indent = match ? match[1] : '';

    // If line ends with { or ( or [ or :, add extra indent
    const trimmedLine = currentLine.trimEnd();
    if (trimmedLine.endsWith('{') || trimmedLine.endsWith('(') || trimmedLine.endsWith('[') || trimmedLine.endsWith(':')) {
      indent += '  ';
    }

    return indent;
  }

  private handleBracketMatching() {
    if (!this.textarea) return;

    const value = this.textarea.value;
    const pos = this.textarea.selectionStart;

    // Clear previous highlights
    this.textarea.classList.remove('bracket-match');

    // Check character before cursor
    if (pos > 0) {
      const charBefore = value[pos - 1];
      const closing = this.bracketPairs.get(charBefore);
      if (closing && this.findMatchingBracket(value, pos - 1, charBefore, closing)) {
        this.textarea.classList.add('bracket-match');
        return;
      }
    }

    // Check character at cursor
    if (pos < value.length) {
      const charAt = value[pos];
      const opening = this.getOpeningBracket(charAt);
      if (opening && this.findMatchingBracket(value, pos, opening, charAt)) {
        this.textarea.classList.add('bracket-match');
      }
    }
  }

  private getOpeningBracket(closing: string): string | null {
    for (const [open, close] of this.bracketPairs) {
      if (close === closing) return open;
    }
    return null;
  }

  private findMatchingBracket(value: string, pos: number, open: string, close: string): boolean {
    let count = 0;
    const isOpening = this.bracketPairs.has(open);

    if (isOpening) {
      // Search forward for matching closing
      for (let i = pos; i < value.length; i++) {
        if (value[i] === open) count++;
        else if (value[i] === close) count--;
        if (count === 0) return true;
      }
    } else {
      // Search backward for matching opening
      for (let i = pos; i >= 0; i--) {
        if (value[i] === close) count++;
        else if (value[i] === open) count--;
        if (count === 0) return true;
      }
    }
    return false;
  }

  private syncLineNumbersScroll() {
    if (this.textarea && this.lineNumbersEl) {
      this.lineNumbersEl.scrollTop = this.textarea.scrollTop;
    }
  }

  private updateLineNumbers() {
    if (!this.textarea || !this.lineNumbersEl) return;

    const lines = this.textarea.value.split('\n');
    const lineNumbers = lines.map((_, i) => `<span>${i + 1}</span>`).join('');
    this.lineNumbersEl.innerHTML = lineNumbers;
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
      this.updateLineNumbers();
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

  toggleLineNumbers(show: boolean) {
    this.showLineNumbers = show;
    localStorage.setItem('editor-line-numbers', show.toString());

    const wrapper = this.container?.querySelector('.editor-wrapper');
    const lineNumbers = this.container?.querySelector('.editor-line-numbers');

    wrapper?.classList.toggle('with-line-numbers', show);
    lineNumbers?.classList.toggle('visible', show);

    if (show) this.updateLineNumbers();
  }

  isLineNumbersVisible(): boolean {
    return this.showLineNumbers;
  }
}