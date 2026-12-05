"""Check explicit source paths between built-ins without compiling Rust modules.

The checker resolves file-level crate/self/super paths, explicit imports,
groups, and aliases. Macro expansion, glob-imported names, and conditional
name shadowing are left to code review and the Cargo package boundary check.
"""

import re


NON_CODE = re.compile(r'(?s)/\*.*?\*/|//[^\n]*|(?:b)?r(?P<hashes>#{0,255})".*?"(?P=hashes)|"(?:\\.|[^"\\])*"')
USE = re.compile(r'\buse\s+([^;]+);')
IDENTIFIER = r'[a-zA-Z_][a-zA-Z_0-9]*'
PATH = re.compile(rf'(?<![\w:]){IDENTIFIER}(?:\s*::\s*{IDENTIFIER})+')
TOKEN = re.compile(rf'{IDENTIFIER}|::|[{{}},*]')


def mask(text):
    return ''.join('\n' if char == '\n' else ' ' for char in text)


def imports(tokens, parent=()):
    """Flatten recursively grouped Rust use declarations into path and alias pairs."""
    while tokens:
        chain = []
        while tokens and tokens[0] not in {'{', '}', ',', 'as'}:
            token = tokens.pop(0)
            if token != '::':
                chain.append(token)
        current = parent + tuple(chain)
        if tokens and tokens[0] == '{':
            tokens.pop(0)
            yield from imports(tokens, current)
        elif current:
            if chain == ['self'] and parent:
                current = parent
            alias = current[-1]
            if len(tokens) >= 2 and tokens[0] == 'as':
                tokens.pop(0)
                alias = tokens.pop(0)
            yield current, alias
        if tokens and tokens[0] == '}':
            tokens.pop(0)
            return
        if tokens and tokens[0] == ',':
            tokens.pop(0)
        elif not chain and current == parent:
            return


def resolve(parts, module, aliases):
    if not parts:
        return ()
    head, *rest = parts
    if head == 'crate':
        return tuple(rest)
    if head == 'self':
        return module + tuple(rest)
    if head == 'super':
        depth = 1
        while rest and rest[0] == 'super':
            rest.pop(0)
            depth += 1
        if depth <= len(module):
            return module[:-depth] + tuple(rest)
        return ()
    if head in aliases:
        return aliases[head] + tuple(rest)
    return ()


def unsafe_imports(source, module, extensions):
    source = NON_CODE.sub(lambda match: mask(match[0]), source)
    if not module or module[0] not in extensions | {"shared"}:
        return []
    owner = module[0]
    aliases = {}
    errors = set()

    def check(target, offset):
        if target and target[0] in extensions and target[0] != owner:
            errors.add((source.count('\n', 0, offset) + 1, target[0]))

    statements = list(USE.finditer(source))
    for statement in statements:
        for parts, alias in imports(TOKEN.findall(statement[1])):
            target = resolve(parts, module, aliases)
            if target or parts == ('crate',):
                if alias != '*':
                    aliases[alias] = target
                check(target, statement.start())
    without_imports = USE.sub(lambda match: mask(match[0]), source)
    for match in PATH.finditer(without_imports):
        components = re.split(r'\s*::\s*', match[0])
        check(resolve(components, module, aliases), match.start())
    return sorted(errors)


def check_builtin_imports(root):
    base = root / 'crates' / 'peninsula-builtins' / 'src'
    extensions = {
        path.name for path in base.iterdir()
        if path.name != "shared" and (path / "mod.rs").is_file()
    }
    errors = []
    for path in sorted(base.rglob('*.rs')):
        module = path.relative_to(base).with_suffix('').parts
        if module[-1] == 'mod':
            module = module[:-1]
        for line, target in unsafe_imports(path.read_text(encoding='utf-8'), module, extensions):
            errors.append(f'{path.relative_to(root)}:{line}: {module[0]} imports {target}')
    return errors
