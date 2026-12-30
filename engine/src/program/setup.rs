//! Recognize a bounded straight-line prefix of an @each body. All dependencies
//! and all outputs fit in the snapshot. An unsupported statement ends the prefix.
use super::*;
use crate::values::{FIRST_NAME, NONE, Op, builtins::BUILTINS};

#[derive(Default, Clone, Copy)]
pub struct Setup {
    pub len: u32,
    pub locals: [u32; 8],
    pub count: usize,
    pub calls: [u32; 8],
    pub functions: usize,
    inputs: u64,
    outputs: u64,
    visits: u8,
}

impl Ast {
    /// Examine the syntax once. Ordinary loops keep their existing representation.
    pub(super) fn each_statement(&mut self, each: Each) -> Stmt {
        use crate::values::store;
        let plan = self.setup(each);
        if plan.len == 0 {
            Stmt::Each(store(&mut self.eaches, each))
        } else {
            Stmt::EachWithSetup(store(&mut self.prepared_eaches, (each, plan)))
        }
    }

    fn setup(&self, each: Each) -> Setup {
        let mut plan = Setup::default();
        if each.body.len < 3 {
            return plan;
        }
        let mut changing = 0;
        for &slot in &self.extra[each.vars as usize..(each.vars + each.vars_len) as usize] {
            if slot < 64 {
                changing |= 1u64 << slot;
            }
        }
        for i in each.body.start..each.body.start + each.body.len {
            let mut next = plan;
            if !next.step(self, self.stmts[i as usize]) {
                break;
            }
            let used = next.inputs | next.outputs;
            if used & changing != 0 || used.count_ones() > 8 {
                break;
            }
            next.len += 1;
            plan = next;
        }
        if plan.len < 3 {
            return Setup::default();
        }
        let mut slots = plan.inputs | plan.outputs;
        while slots != 0 {
            plan.locals[plan.count] = slots.trailing_zeros();
            plan.count += 1;
            slots &= slots - 1;
        }
        plan
    }
}

impl Setup {
    fn step(&mut self, ast: &Ast, statement: Stmt) -> bool {
        match statement {
            Stmt::SetLocal(slot, e) if slot < 64 => {
                if !self.pure(ast, e) || self.inputs & (1u64 << slot) != 0 {
                    return false;
                }
                self.outputs |= 1u64 << slot;
                true
            }
            // A conditional update must refer to an already initialized slot.
            Stmt::If(pos, 1) => {
                let i = pos as usize;
                if ast.extra[i + 2] != 1 || ast.extra[i] == NONE || !self.pure(ast, ast.extra[i]) {
                    return false;
                }
                let update = ast.stmts[ast.extra[i + 1] as usize];
                matches!(update, Stmt::SetLocal(s, _) if s < 64 && self.outputs & (1u64 << s) != 0)
                    && self.step(ast, update)
            }
            _ => false,
        }
    }
    // Limit the number of expressions inspected, including any untaken branch.
    fn pure(&mut self, ast: &Ast, e: u32) -> bool {
        if self.visits == 96 || e == NONE {
            return false;
        }
        self.visits += 1;
        match ast.exprs[e as usize] {
            Expr::Local(s) if s < 64 => {
                self.inputs |= (1u64 << s) & !self.outputs;
                true
            }
            Expr::Lit(_) => true,
            Expr::List(id) => ast.lists[id as usize].len == 0,
            Expr::Bin(Op::Eq | Op::Ne, a, b) => self.pure(ast, a) && self.pure(ast, b),
            Expr::If(i) => ast.extra[i as usize..i as usize + 3].iter().all(|&v| self.pure(ast, v)),
            Expr::Call(id) => {
                let c = ast.calls[id as usize];
                let a = c.args;
                if c.whose != Whose::Global
                    || c.slot == NONE
                    || a.rest != NONE
                    || a.keyword_rest != NONE
                    || a.named_len != 0
                    || c.dynamic_name.len != 0
                {
                    return false;
                }
                let Some(b) = BUILTINS.get(c.sym.wrapping_sub(FIRST_NAME) as usize) else {
                    return false;
                };
                if !matches!(b.name, "map-get" | "map-has-key" | "nth" | "type-of" | "append") {
                    return false;
                }
                if !self.calls[..self.functions].contains(&c.slot) {
                    if self.functions == self.calls.len() {
                        return false;
                    }
                    self.calls[self.functions] = c.slot;
                    self.functions += 1;
                }
                ast.extra[a.start as usize..(a.start + a.len) as usize].iter().all(|&v| self.pure(ast, v))
            }
            _ => false,
        }
    }
}
