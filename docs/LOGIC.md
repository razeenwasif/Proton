# Logic — Proton's logic mode

A calculator and a solver for logic, in a tab of its own:
- the calculator after [logic-calculator.com](https://logic-calculator.com/):
  truth tables, properties, normal forms, Karnaugh maps, equivalence and
  arguments for any formula;
- the solver after John Slaney's
  [Logic for Fun](https://logic4fun.comp.anu.edu.au/): a puzzle written as
  sorts, functions and constraints in first-order logic, and every model of
  it found;
- proofs: semantic tableaux, natural deduction, sequent calculus and
  resolution, built by Proton or written by you and checked line by line.

An agent can read, solve and prove too. Asked for on 2026-10-30.

## Decided (2026-10-30)

- **The label is "Logic"**, on the rail and the title bar, on **⌃6**, after
  Circuit's ⌃5 (⌃7 until Notebook went to Baryon on 2026-11-09). In the code it is `logic`: `ModeId::Logic`, the crate
  `proton-logic`, the core module `logic`, `ui/logic*.js`, commands `Logic*`
  and events `logic*`.
- **Two languages, one meaning.** Proton's own (below) is what Proton writes
  and the agent is taught. Logic4Fun's is read and written too, since every
  construct of one has a construct of the other: a Logic4Fun puzzle opens as
  itself, and "Save as Logic4Fun" gives the text of its three boxes to paste
  into the site. The person chose both, after seeing the two side by side.
- **Nothing is taken from FINDER or the site's code.** The solver is
  Proton's own, written from what the language means, as the site's guide and
  syntax page describe it. The site's puzzles are its own work: none is
  shipped or copied into the tests; the tests use puzzles written here.
- **Documents are text files that diff,** Proton's rule: `.logic` for
  theories and worksheets, `.proof` for proofs, `.l4f` for Logic4Fun's text.
- **The engine is Rust, in the core,** a new crate with no new external
  crates. Circuit's Quine–McCluskey and synthesis are reused, not copied:
  `proton-logic` depends on `proton-circuit`.
- **Built next,** ahead of the Notebook and Research backlogs, at the
  person's word on 2026-10-30.

## Proton's language

One language for a calculator line, a puzzle and a proof's formulas. A file
is a list of statements, one to a line; `#` starts a comment.

```
# Four spies
spy   = American | Belgian | Cuban | Dane      # a sort, its elements named
place = Egypt | France | Greece | Haiti
level = retired < on_run < new < full          # named, and ordered

location: spy -> place  one-to-one             # a function, and its kind
status:   spy -> level  one-to-one

status(Cuban) > status(Belgian)                # a constraint
location(Dane) = France
all s: status(s) = retired <-> location(s) = Greece
status(American) = on_run
all s: location(s) = Haiti <-> status(s) = new
```

```
# Eight queens
file = 1..8
rank = 1..8
queen: file -> rank  one-to-one
all a, b: a != b -> abs(queen(a) - queen(b)) != abs(a - b)
```

- **Sorts:** `name = A | B | C` (elements named), `name = a < b < c`
  (named, ordered), `name = 1..8` (numbers), `name = size 5` (five elements,
  `name1` to `name5`), `name = size 3..6` (a size the solver may choose).
  `bool` and `int` are built in.
- **Vocabulary:** `f: s1, s2 -> s3` a function, `p: s1, s2 -> bool` a
  predicate, `c: s` a constant, `p, q, r: bool` propositions. After the
  type: `one-to-one`, `onto`, `partial` (some arguments have no value;
  `defined(f(x))` says which), `symmetric` (for two arguments, either order).
- **Formulas:**
  - connectives `not`, `and`, `or`, `xor`, `->`, `<->`, and `true`,
    `false`; each also as a symbol (`¬ ∧ ∨ ⊕ → ↔ ⊤ ⊥`) and as the
    calculators' ASCII (`! ~ & && | || ^ => <=> ⊃`), so anything pasted
    from a textbook or another calculator reads;
  - `=`, `!=`, `<`, `<=`, `>`, `>=`; `+`, `-`, `*`, `abs( )`, `min( )`,
    `max( )`, `succ( )`, `pred( )` on numbers and ordered sorts;
  - quantifiers `all x: F`, `some x: F`, the sort said when it cannot be
    inferred (`all x in spy: F`), several at once (`all a, b: F`), and
    counting ones: `exactly 2 x: F`, `at least 1 x: F`, `at most 3 x: F`;
  - `and` binds tighter than `or`, which binds tighter than `->`, then
    `<->`; `->` groups to the right. Nothing depends on a setting.
- **Questions, for the calculator:** a line beginning `?` is asked, not
  assumed. `? p -> q` (what is this formula), `? p, p -> q |= q` (does the
  argument hold), `? p -> q == !q -> !p` (are these the same), `? some …`
  (is there a model). A worksheet is a file of questions.
- **Logic4Fun's language** is read as the site's syntax page gives it:
  `Sorts:` / `Vocabulary:` / `Constraints:` sections, `enum:`,
  `cardinality`, `function { … }`, `{all_different}`, `ALL`, `SOME`, `DIF`,
  `EST`, `IMP`, clause form with `->` and `;`, `%` comments. Written back,
  the same: a `.l4f` file is the three boxes under their headings.

## The calculator

For the formula or question on the line at the cursor, or typed into the
calculator's box:
- **The truth table**, columns for each subformula if asked, up to 16
  propositions shown; past that, the questions below are answered by search
  instead of by table.
- **Properties:** tautology, contradiction or contingent; satisfiable, with a
  model; the number of models.
- **Equivalent forms:** negation normal form, CNF and DNF, the full (canonical)
  CNF and DNF, the least sum of products and product of sums (Circuit's
  Quine–McCluskey; as a formula is typed up to 10 propositions, past that
  when asked), and the formula in NAND only and NOR only.
- **A Karnaugh map** for two to six propositions, groups ringed, as Circuit
  draws them.
- **Equivalence** of two formulas, with a row where they differ if they do.
- **Arguments:** valid, or a countermodel; and a proof of it, in the system
  chosen (below).
- **A truth table to a formula:** a column of 0s and 1s, or a table typed in,
  read back as a formula.
- **Build in Circuit:** the formula drawn as a circuit in Circuit, AND/OR,
  NAND or NOR, its truth table its test.
- Formulas with quantifiers go to the solver and the provers instead.

## The solver

- **A theory's models found:** each sort given its elements, each function a
  table, every constraint true. Shown as tables — a function of one argument
  as a row, of two as a grid — the first model at once, and the next ones on
  asking; or "no model", or "no model within the time".
- **How:** each function's value at each argument is a cell; constraints are
  instantiated over the sorts, a cell at a time as the search reaches them;
  a cell with one value left is set; `one-to-one` is kept as a whole; the
  search takes the cell with fewest values left. Symmetry between elements
  nothing names is broken, so a model is not found twice in another order.
  Counting is exact; enumeration can be stopped.
- **When there is no model:** the smallest set of constraints that already
  has none is found and those lines are marked, as the site's Diagnose does.
- **Sizes it is measured on:** eight queens (all 92 models), a five-house
  Einstein puzzle, and a 9×9 Sudoku, each in under a second.

## Proofs

A `.proof` file names its system, its premises and its goal, then a line per
step: a number, a formula (or sequent, or clause), the rule and the lines it
uses. Proton checks each line and says why one is wrong; and it can find a
proof, which it writes in the same form.

```
system fitch
premises p -> q, q -> r
goal p -> r

1  p -> q          premise
2  q -> r          premise
3  | p             assume
4  | q             →E 1, 3
5  | r             →E 2, 4
6  p -> r          →I 3-5
```

- **Semantic tableaux:** propositional, and first-order with free variables
  and unification. Built by Proton and drawn as a tree, each branch closed or
  open; an open branch read as a countermodel.
- **Natural deduction, Fitch style:** subproofs as bars, introduction and
  elimination for each connective, the quantifiers with their conditions on
  new names, and `=`. Checked line by line; found by search — always for
  propositional logic, within a bound for first-order.
- **Sequent calculus:** Gentzen's LK, its rules as named; a proof a tree,
  written as numbered lines; checked, and found by search.
- **Resolution:** the formula to clauses with each step shown — negation
  normal form, prenex, Skolem functions, CNF — then resolvents, with
  unification for first-order, to the empty clause.
- **When no proof is found,** a countermodel is looked for with the solver,
  so "not valid" comes with a reason where one is small enough to find.

## The window

- **The home page:** the project's `.logic`, `.proof` and `.l4f` files, and
  New theory, New worksheet and New proof.
- **An editor and a panel.** The editor is a text area coloured as it is
  typed, as Notebook's coding practice has. The panel on the right shows,
  for the line at the cursor: the calculator's results, the solver's models,
  or a proof's check, each line marked.
- **Keys:**
  - `⌘↩` asks the line at the cursor; `⌘⇧↩` solves the theory or checks the
    proof.
  - `⌘S` saves; `⎋` stops a search.
  - The calculator's symbol buttons type `¬ ∧ ∨ → ↔ ⊨`; typed ASCII is read
    as the same.
- **Edits are held until ⌘S,** and the quit prompt names an unsaved file.

## The agent

- **Tools:**
  - `logic_ask` answers a calculator question: a table, properties, forms,
    validity.
  - `logic_solve` gives a theory's models, or the lines that conflict.
  - `logic_prove` finds or checks a proof in a named system.
  - `logic_read` and `logic_write` read and change a file, its changes held
    until saved.
- **`@logic`** sends the file on screen, the line at the cursor and the last
  result.
- **With Notebook:** "Logic practice", made from the sources and checked by
  the engine before it is kept — formulas to classify, arguments to prove,
  puzzles to encode — each opened in Logic. (Gone with Notebook, to Baryon,
  on 2026-11-09.)

## Not built, and why

These are the backlog's "Later builds" under Logic: other proof systems and
other logics, for a complete logic workbench.
- Hilbert-style axiomatic proofs; tree-shaped natural deduction.
- Step-by-step Boolean simplification, each law named.
- Herbrand models; equality by paramodulation.
- DPLL and CDCL with the search shown, for large propositional problems.
- Modal logics (K, T, S4, S5) with tableaux and Kripke countermodels;
  intuitionistic logic, with Kripke countermodels; three-valued and fuzzy
  logics; relevant logics.
- LTL and CTL model checking.
- Syllogisms with Venn diagrams.
- English to logic and back, by the agent.
- A statement handed to Lean in Research.

## Milestones

Each lands with its tests passing.

**Built** (2026-10-30, L0–L9 all): L0 — `crates/proton-logic`: Proton's language
read statement by statement (a statement runs on past a line ending in an
operator or with a bracket open), each mistake named at its line and column;
printed back with only the brackets its meaning needs, which 5,000 random
formulas read back unchanged; typed, each variable's sort found from what it
is given to and undeclared names in a formula's place taken as propositions;
Logic4Fun's three sections read — `enum:` as ordered sorts, `cardinality = n`
as `0..n-1`, clause form with its free variables meant for every value,
`(A) = (B)` between formulas as `A <-> B`, `DIF` as `abs(a - b)`, `EST` as
`defined`, FINDER's settings left out and named — and written back with every
connective bracketed, counting quantifiers spelt out in `SOME`, and a range
not starting at 0 written from 0 with the numbers said of it moved too
(refused where that would change the meaning); and formulas worked out in a
model, partial functions' missing values included, a model's tables checked
against their kinds (one-to-one, onto, symmetric, total). Checked on a
puzzle written here in both languages, and on eight queens. Logic4Fun's text
is checked by reading it back, not by the site's solver.
L1 — the calculator's engine (`calc`): a question's formulas made
propositional, `=` and `!=` between formulas read as `<->` and `xor`;
truth tables up to 16 propositions, with a column for each part of a
formula up to 10; tautology, contradiction or contingent, with a model and
a row that falsifies it, and the models counted up to 20 propositions —
past that, the formula is made clauses by Tseitin's encoding and searched
by DPLL, which answers without counting (an argument over 26 propositions,
a chain of 30); arguments valid or a countermodel; equivalence or a row
where two formulas differ; negation normal form, CNF and DNF by
distributing (clauses that hold anyway, or that another already says,
dropped), the full forms, and — up to 10 propositions, quick enough to
answer as a formula is typed — the least sum of products and product of
sums by Circuit's Quine–McCluskey, with NAND-only and NOR-only forms built
from them; and a column of `0`, `1` and `x` read back as formulas. A form
too long to read is left out rather than made: negation normal form's size
is reckoned first, since `<->` and `xor` double what they hold. Each form
is checked equivalent to its formula by truth table.
L2 — the mode: `ModeId::Logic` on ⌃8, after Circuit, its layout the
project's files and a Worksheet stage; its home page of `.logic`, `.proof`
and `.l4f` files, three folders deep, and New worksheet or theory, each
starting with an example; the file typed in a text area over its own
colouring, held in the core until ⌘S and named in the quit prompt, its
mistakes marked by line; the statement at the caret asked a moment after the
caret settles or the typing stops — answered with the file's declarations
and not its other constraints, so a mistake elsewhere does not stop it, and
a statement over several lines answered from any of them — and drawn: the
verdict, the truth table with a column a part, the counterexample or
differing rows marked, the forms with a copy button each, the least forms
found past 10 propositions when asked, the Karnaugh map (drawn by
`ui/kmap.js`, which Circuit's analysis now shares), and Build in Circuit,
which makes the formula's table a circuit — AND/OR, NAND or NOR — in a
`logic.circuit` project, its table the test "truth" (`CircuitFromTable`); a
column of 0, 1 and x read back as formulas; and symbol buttons for ¬ ∧ ∨ →
↔ ⊕ ⊨ ∀ ∃. NAND and NOR forms no longer write a double negation for a
term of one literal. Checked in the browser suite and in WebKit.
L3 — the model finder (`solve`): each function's value at each argument,
each predicate's truth, constant and proposition a cell; constraints
compiled once, names resolved, and each `all` and `and` at the top spread
into instances, those true from the start dropped; each instance worked out
three ways (true, false, not known yet) with the cells set so far, a false
one a dead end and one with a single cell open striking off that cell's
values that would make it false; one-to-one kept as a whole, symmetric
functions a cell a pair, onto checked of each model; the search setting the
open cell with fewest values left, keeping the first models and, when asked,
counting them all; sorts with a range of sizes searched smallest first; a
stop, and a time limit. Every model it finds is checked by L0's evaluator,
which shares nothing with it. Counted right: three friends' one answer,
n queens (2, 10, 4, 92 — 92 from Logic4Fun's text too), Latin squares (12,
576), the Petersen graph's 3-colourings (120), the pigeonhole principle
(none), counting quantifiers, partial functions, onto, symmetric, and a
derangement's smallest size; a 9×9 Sudoku from a third of its clues in
37 ms (release). In the window: ⌘⇧↩ or the search button finds a theory's
first hundred models on a thread, ⎋ stops it, "Count them all" counts for up
to 20 s; the panel's Models tab shows them one at a time — a constant's
value, a function of one argument as a row, of two as a grid, of more as a
list — with how many there are, or "No model: the constraints cannot all
hold". Symmetry between unnamed elements is not broken yet: it is L4's.
L4 — symmetry, no model explained, and the rest of Logic4Fun's language.
A sort given by a size, whose elements no constraint names, orders,
counts from or steps through, has interchangeable elements: when finding
models (not counting them, so counts stay exact), of the elements nothing
set so far mentions only the first is tried — the least-number rule — so
models differing only in which unnamed element is which are found once,
and said so. With no model, each constraint and each one-to-one or onto is
taken away in turn and kept only if without it there would be a model: the
fewest that cannot all hold, listed with their text and marked in the
gutter (minimal unless a search ran out of time). Logic4Fun's negated
comparisons (`!<=`, `!>=`, `!<>`) are read; `X alias Y` gives X a second
name, Y, as `natnum`'s `nat` is, and one naming a sort already declared is
refused. Every puzzle of the solver's tests has as many models through
Logic4Fun's text as in Proton's, and a file using the language at large —
sizes from other sorts, cardinality ranges, aliases, EST, MIN and MAX, SUCC,
NOT, XOR, IMP and IFF both ways, clause form with `;`, a predicate between
its arguments, constants — has the models worked out by hand.
L5 — semantic tableaux (`tableau`). An argument's premises and its
conclusion denied are expanded by Smullyan's rules, the cheapest first —
literals, then the α rules and existentials, then the β splits, then
universals — and a branch closes on two literals that contradict. First-
order: a universal is instantiated with a new free variable and put back to
be used again; an existential with a Skolem function of the branch's free
variables; literals close by unification, and one substitution must close
every branch, so the search goes back over its choices with a bound on free
variables raised from 1 to 12 — leanTAP's plan, written from the method.
A propositional argument that fails is expanded whole and its open branch
read as a countermodel; a first-order one has a countermodel of up to four
individuals found by the model finder, which knows equality: so `=` and `<`,
which the prover takes as plain predicates, never make it wrong — a proof
that needs equality's rules is "not decided", not refuted. A worksheet's
undeclared functions and predicates are loose — of one sort, individuals —
so `? all x: man(x) -> mortal(x), man(socrates) |= mortal(socrates)` needs
no declarations; in a file that declares anything, an undeclared name is
still a mistake, and `=` between two undeclared names is "if and only if"
only when neither is anything's argument. In the window, an argument shows
its verdict (valid, not valid, or not decided, with Try harder for ten
seconds), its table when it is propositional, its countermodel — a row, an
open branch, or a model's tables — and its tableau drawn as a tree, each
line numbered with where it came from and each branch closed (× and the two
lines) or open (○). Checked on modus ponens line by line, the textbook's
propositional arguments, Barbara, both quantifier swaps, the drinker,
Pelletier's 20 and 26, and countermodels checked by the evaluator.
L6 — natural deduction, Fitch style (`fitch`). A `.proof` file's header
names its premises and goal; each line after is read from the right — what
it cites, then its rule, then the formula — so a line that cannot be read
is said and the rest still checked. Rules are written by *forall x*'s names
(`∧E`, `→I`, `¬E`, `IP`, `∀E`, `=E`…) and read by the others courses use —
`->E`, `⊃E`, `MP`, `Simp`, `Conj`, `RAA` either way, `modus tollens`,
`ex falso` — as the person said none. Each line is checked against its rule:
what it cites must be before it and not inside a subproof that has ended; a
subproof cited must have ended just there, in a subproof still open; a bar
too many needs an assumption above it; `∀I` and `∃E` need a name nothing
still assumed, nor the conclusion, mentions; `=E` puts equals for equals in
some places or all. A mistake is said on its line in words (“→E needs q,
the antecedent of 2: line 3 is p”), and a proof is complete when every line
is right and the last, outside every subproof, is the goal. Proofs are found
by a search back from the goal by its introduction rule and forward from
what is had by the elimination rules — cases split on a disjunction or an
existential, universals instantiated with the names about, indirect proof
last — searched shallow first, so what it finds is short: De Morgan's
`¬(p ∧ q) ⊢ ¬p ∨ ¬q` in 13 lines, `¬∀x P(x) ⊢ ∃x ¬P(x)` in 9, Peirce's law
in 11, each in under a millisecond. What it finds is written as a `.proof`
file and checked as any proof is, before it is shown. In the window a proof
file's lines are coloured (numbers, bars, rules), marked right or wrong in
the gutter, and the line at the caret answered with its rule's check and
the proof's; Find a proof shows one under the header, and Write it in puts
its lines in place of the file's, as typing would (⌘Z takes them back). A
valid argument in a worksheet offers its natural-deduction proof too, to
copy as a `.proof` file.
L7 — the sequent calculus (`sequent`) and resolution (`resolution`), in
`.proof` files that say `system sequent` or `system resolution`, read,
checked and found through one door (`proofs`), which Fitch's files now use
too. A sequent line is `Γ ⊢ Δ` (or `|-`), its rule and the lines above it in
the tree; sides are sets, and a line above may leave out what the one below
has, so LK's rules and G3's both check, with `WL`, `WR`, `CL`, `CR` and
`Cut` read. Rules are named by connective and side (`∧L`, `→R`, `∀L`), the
connective spelled any common way (`&L`, `->R`, `allL`); `∀R` and `∃L` need
a name the sequent below does not mention. Sequent proofs are found by
working up from the argument — rules that lose nothing first, then those
that split, then universals on the left and existentials on the right given
terms, as few as will do — so a propositional argument that fails is said
not to hold. Resolution puts each premise and the goal denied into clause
form, each step shown — no `→`, `↔` or `xor`; negations in; each quantifier
its own variable, moved to the front; Skolem functions `sk1`, `sk2`, …
numbered through the argument; clauses — and the finder writes those steps
as comments above its lines. In a clause, `u` to `z` (with digits or primes)
are variables unless the header uses them as names, and `false` is the empty
clause; a line is `premise k` or `goal` (a clause of that formula, an
instance of one, or one with more beside it), `resolve i, j` or `factor i`.
Refutations are found by saturation, the lightest clause first, with
factoring, tautologies dropped and clauses subsumed by one no longer set
aside — a clause subsumes its own factors as sets, so a longer clause never
subsumes a shorter one, or factoring would be lost (Pelletier 26 was "not
holding" until that was right). When the clauses saturate, the argument does
not hold. Both systems prove every argument L5's tableaux were tried on and
refuse the ones that do not hold; on this Mac, in release builds, Pelletier
26 takes 4 ms either way (51 sequent lines, 30 resolution lines), the rest
under a millisecond. In the window, an argument that holds or is undecided
offers each system's proof — Natural deduction, Sequent calculus,
Resolution — to read and copy as a `.proof` file; a proof file finds its
own system's.
L8 — the agent, and Notebook. Five tools answer in words: `logic_ask` (the
calculator, on a question given or a line of a file — the truth table while
it has five propositions or fewer, the verdict, the forms, a countermodel's
row), `logic_solve` (a theory's models, each symbol's values said, or the
lines that cannot all hold, quoted; ten seconds at most, the file on screen
showing them too), `logic_prove` (a proof found in a named system, checked
by Proton before it is given, or a `.proof` file checked line by line),
`logic_read` (the file open, numbered, with its mistakes, and the project's
Logic files) and `logic_write` (a file changed by `old_text`/`new_text` or
made whole, opened in Logic and held until saved — with an unsaved file
open, another is refused). `@logic` sends the file on screen, the line at
the cursor (the window asks each line the caret moves to, so the core
knows it) and what Logic said of it, and the last search's models. Logic's
window has the agent's dock, shut until asked for, as Circuit's. Notebook
makes "Logic practice" (kept as `studio/logic/V001.json`): formulas to
classify — tautology, contradiction or contingent; valid or not; equivalent
or not — arguments to prove in a named system, and puzzles to write as
theories. Each is checked by the engine before it is kept: a claim against
the calculator (or, past propositions, the tableau), an argument by finding
its proof (kept as the reference answer), a puzzle by counting its
reference theory's models, which must be as many as it says; a problem the
engine disagrees with is left out. A formula is answered in Notebook by
choosing; each problem opens in Logic as a file in a folder named for the
set — a worksheet line, a `.proof` header to write under, or the puzzle as
comments — written the first time and opened as the student left it after.
L9 — measured (below), and what measuring found mended. Resolution could not
prove Pelletier 12, three propositions in nested biconditionals: distributing
to clauses made thousands, past the 256 written out, though three
propositions have 27 clauses at most — clause form now drops a literal said
twice, a clause with a literal and its negation, and a clause said before,
as it distributes. Natural deduction could not prove it either, though this
page promised a proof always for propositional logic: the search had no way
to use a biconditional neither side of which it had. Now an argument of
propositions the search does not prove in its first second (or half its
time, if less) is proved by cases — `p ∨ ¬p` for each proposition in turn,
a subproof for each side — and at each case's end, every proposition
decided, the goal (or a premise's falsity, then anything) is built by
Kalmár's construction, a connective at a time, never searched for. Such a
proof is long (Pelletier 12's is 285 lines) and certain: forty random
tautologies of four propositions nested four deep are proved in all three
systems by a test. In the window, a keystroke in a long file coloured all of
it again and laid out every line: 55 ms a key at 2,000 lines. Lines are now
blocks, coloured once and kept, and only the run that changed is put back;
the gutter adds or takes numbers off its end and changes only the marks that
moved.

| | What | Proved by |
|---|---|---|
| **L0** | `proton-logic`: the language — parsed, typed, printed back the same; Logic4Fun's read and written; formulas evaluated | round trips; each construct against its meaning; Logic4Fun and Proton texts of one puzzle reading as one theory |
| **L1** | The calculator's engine: truth tables, properties, forms, equivalence, arguments with countermodels, table to formula; a SAT search past 16 propositions | each against hand-worked cases; forms checked equivalent to their formula by table |
| **L2** | The mode: `ModeId::Logic` on ⌃8, its home page, the editor, the calculator panel, Karnaugh maps, Build in Circuit, ⌘S and the quit prompt | core tests of the events; the browser suite |
| **L3** | The solver: sorts, functions, predicates, constants, one-to-one, numbers, counting quantifiers; models shown, counted and enumerated | puzzles written here with known answers; eight queens' 92 |
| **L4** | The rest of Logic4Fun's language (partial functions, `EST`, cardinality ranges, clause form); "no model" diagnosed; measured | the same puzzle in both languages, the same models; timing budgets |
| **L5** | Semantic tableaux, propositional and first-order, drawn; countermodels from open branches | valid and invalid arguments with known answers |
| **L6** | Natural deduction (Fitch): `.proof` files checked line by line, and found | proofs written here, right and wrong, each error named |
| **L7** | Sequent calculus and resolution: checked and found; clause form shown step by step | the same arguments as L5, by each system |
| **L8** | The agent's tools, `@logic`, Notebook's logic practice | through `run_tool`, as the other tools are tested |
| **L9** | Measured; docs; the status page | timing budgets |

## Measured (L4)

On this Mac, an M-series, release builds (`cargo test --release -p
proton-logic --test l4 -- --nocapture`); the budgets are asserted there, and
a debug build only says how long.

| Search | Took | Choices | Budget |
|---|---|---|---|
| Eight queens, all 92 models | 16 ms | 662 | 1 s |
| The five houses (Einstein's), every answer: one | under 1 ms | 37 | 1 s |
| A Sudoku of 17 clues (the first of Gordon Royle's list) | 224 ms | 1,456 | 1 s |
| A Sudoku from a third of its clues | 37 ms | 24 | — |

In a debug build the 17-clue Sudoku takes 1.2 s. The Sudoku is written with
`!=` between every pair of cells that share a row, a column or a box, so the
search sees no "all different" of its own; giving it one, for sorts it can
recognise, would make the hard ones quicker still, and waits until one is
slow in earnest.

## Measured (L9)

Release builds on this Mac (`cargo test --release -p proton-logic --test
measured -- --nocapture --test-threads 1`), budgets asserted there.

**Pelletier's problems** (*Seventy-five problems for testing automatic
theorem provers*, 1986), the 37 of 1–44 that need no equality and are not
Andrews' challenge, written here in Proton's language. All hold, and none is
said not to by anything.

| | Proved | Slowest | Median | Lines, most and median |
|---|---|---|---|---|
| Semantic tableau (the panel's, 0.8 s as typed) | 37 | 0.3 ms | 0.1 ms | — |
| Natural deduction (Fitch) | 29 | 133 ms (P21) | 0.5 ms | 285 (P12, by cases), 20 |
| Sequent calculus | 37 | 5 ms (P20) | 0.2 ms | 56, 17 |
| Resolution | 37 | 5 ms (P29) | 0.2 ms | 56, 7 |

Natural deduction finds no proof of P18, P19, P26, P33, P35, P39, P40 or P42
in the window's three seconds — its search, back from the goal by
introductions and forward by eliminations, is bounded for first-order
logic, as this page says — and why each escapes it has not been looked
into. The sequent calculus and resolution prove all eight, and the window
and the agent offer them.

**The calculator**, on chains of conditionals over n propositions:

| Question | Took | Budget |
|---|---|---|
| 10 propositions: the table and the least forms, as typed | 16 ms | 300 ms |
| 16: the table shown, 65,536 rows | 25 ms | 500 ms |
| 20: the rows counted, not shown | 168 ms | 1 s |
| 60: a contradiction found by search | 6 ms | 500 ms |
| An argument over 12 | 0.7 ms | 300 ms |
| An equivalence over 12 | 1.4 ms | 300 ms |

**What runs as a file is typed**, since the core reads the file, and checks a
proof, on each edit it is sent:

| On each edit | Took | Budget |
|---|---|---|
| A theory of 2,002 lines read and type-checked | 7.6 ms | 100 ms |
| A proof of 601 lines checked | 5.9 ms | 100 ms |
| P26's sequent proof (51 lines) checked | 1.3 ms | 50 ms |
| P26's resolution refutation checked | 0.4 ms | 50 ms |

**In the window** (`tests/ui/suite-logic.js`, Chromium), a file of 2,000
lines: Logic's own repainting after a keystroke went from about 43 ms to
6 ms, and after a new line to 8–14 ms; the browser's own layout of the text
area, which Proton does not draw, is about 12 ms more at that length. The
budgets asserted are 16 ms and 30 ms.

## Open

- **Which rules Fitch uses.** Settled at L6: Proton writes *forall x*'s
  names and reads the common others; a course with names of its own is a
  line in `fitch::RULES`.
