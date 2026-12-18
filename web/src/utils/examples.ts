interface Example {
  id: string;
  name: string;
  mode: 'calculate' | 'simplify' | 'calculus' | 'groebner' | 'prove';
  input: string;
  description: string;
}

const EXAMPLES: Example[] = [
  // Calculate examples
  {
    id: 'arithmetic',
    name: 'Basic Arithmetic',
    mode: 'calculate',
    input: '2 + 3 * 4',
    description: 'Order of operations',
  },
  {
    id: 'quadratic',
    name: 'Quadratic Formula',
    mode: 'calculate',
    input: '(-b + sqrt(b^2 - 4*a*c)) / (2*a)',
    description: 'Quadratic formula with symbols',
  },
  {
    id: 'trig-identity',
    name: 'Trigonometric Identity',
    mode: 'calculate',
    input: 'sin(x)^2 + cos(x)^2',
    description: 'Pythagorean identity',
  },
  {
    id: 'euler',
    name: 'Euler\'s Identity',
    mode: 'calculate',
    input: 'e^(i*pi) + 1',
    description: 'e^(iπ) + 1 = 0',
  },

  // Simplify examples
  {
    id: 'expand-square',
    name: 'Expand Square',
    mode: 'simplify',
    input: '(x + 1)^2 - (x - 1)^2',
    description: 'Difference of squares',
  },
  {
    id: 'trig-simplify',
    name: 'Trig Simplification',
    mode: 'simplify',
    input: 'sin(x)^2 + cos(x)^2 + tan(x)*cot(x)',
    description: 'Multiple trig identities',
  },
  {
    id: 'log-simplify',
    name: 'Logarithm Simplification',
    mode: 'simplify',
    input: 'log(a*b) - log(a) - log(b)',
    description: 'Log properties',
  },
  {
    id: 'rational-simplify',
    name: 'Rational Expression',
    mode: 'simplify',
    input: '(x^2 - 1) / (x - 1)',
    description: 'Cancel common factors',
  },

  // Calculus examples
  {
    id: 'diff-poly',
    name: 'Polynomial Derivative',
    mode: 'calculus',
    input: 'x^3 + 2*x^2 - 5*x + 3\ndiff x',
    description: 'Derivative of polynomial',
  },
  {
    id: 'diff-trig',
    name: 'Trigonometric Derivative',
    mode: 'calculus',
    input: 'sin(x^2)\ndiff x',
    description: 'Chain rule with trig',
  },
  {
    id: 'diff-chain',
    name: 'Chain Rule',
    mode: 'calculus',
    input: 'exp(sin(x))\ndiff x',
    description: 'Exponential of sine',
  },
  {
    id: 'int-poly',
    name: 'Polynomial Integral',
    mode: 'calculus',
    input: '3*x^2 + 2*x + 1\nintegrate x',
    description: 'Indefinite integral',
  },
  {
    id: 'int-definite',
    name: 'Definite Integral',
    mode: 'calculus',
    input: 'x^2\nintegrate x from 0 to 1',
    description: 'Definite integral [0,1]',
  },
  {
    id: 'int-trig',
    name: 'Trigonometric Integral',
    mode: 'calculus',
    input: 'sin(x)\nintegrate x from 0 to pi',
    description: 'Integral of sin(x)',
  },
  {
    id: 'series-sin',
    name: 'Taylor Series sin(x)',
    mode: 'calculus',
    input: 'sin(x)\nseries at x=0 order 8',
    description: 'Maclaurin series for sin',
  },
  {
    id: 'series-exp',
    name: 'Taylor Series exp(x)',
    mode: 'calculus',
    input: 'exp(x)\nseries at x=0 order 6',
    description: 'Maclaurin series for e^x',
  },

  // Gröbner basis examples
  {
    id: 'groebner-linear',
    name: 'Linear System',
    mode: 'groebner',
    input: 'x + y - 1\n2*x - y - 1\nx, y',
    description: 'Solve linear equations',
  },
  {
    id: 'groebner-circle',
    name: 'Circle-Line Intersection',
    mode: 'groebner',
    input: 'x^2 + y^2 - 1\nx + y - 1\nx, y',
    description: 'Intersect circle and line',
  },
  {
    id: 'groebner-three',
    name: 'Three Variables',
    mode: 'groebner',
    input: 'x^2 + y^2 + z^2 - 1\nx + y + z - 1\nx*y + y*z + z*x - 1\nx, y, z',
    description: 'System in 3 variables',
  },

  // Proof examples
  {
    id: 'prove-simple',
    name: 'Simple Equality',
    mode: 'prove',
    input: 'x + y = y + x\nrw add_comm',
    description: 'Commutativity of addition',
  },
  {
    id: 'prove-ring',
    name: 'Ring Normalization',
    mode: 'prove',
    input: '(x + y)^2 = x^2 + 2*x*y + y^2\nring',
    description: 'Expand square using ring tactic',
  },
  {
    id: 'prove-linarith',
    name: 'Linear Arithmetic',
    mode: 'prove',
    input: 'x > 0 -> y > 0 -> x + y > 0\nlinarith',
    description: 'Linear arithmetic reasoning',
  },
  {
    id: 'prove-induction',
    name: 'Induction',
    mode: 'prove',
    input: '∀ n : ℕ, sum_{i=0}^n i = n*(n+1)/2\ninduction n with n ih\n· simp\n· simp_all [sum_range_succ, Nat.mul_add, Nat.add_mul]\n  <;> ring_nf at * <;> nlinarith',
    description: 'Sum of first n naturals (sketch)',
  },
];

export class ExampleLibrary {
  static getAll(): Example[] {
    return EXAMPLES;
  }

  static get(id: string): Example | undefined {
    return EXAMPLES.find(ex => ex.id === id);
  }

  static getByMode(mode: Example['mode']): Example[] {
    return EXAMPLES.filter(ex => ex.mode === mode);
  }
}