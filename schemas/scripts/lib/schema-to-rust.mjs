/**
 * JSON Schema → Rust struct/enum translator.
 *
 * Handles:
 *   - Flat structs (type: object + properties)
 *   - Nested $defs (emitted as separate types)
 *   - String enums (emitted as Rust enums with #[serde(rename = ...)])
 *   - $ref to local $defs and to other schema files (file refs are pre-inlined upstream)
 *   - Vec<T> for arrays
 *   - BTreeMap<String, T> for objects with additionalProperties only
 *   - Optional fields (non-required → Option<T>)
 *
 * Does NOT handle (out of scope for this sprint):
 *   - oneOf / anyOf / allOf
 *   - Tuple types
 *   - Number formats (always emits f64 for type:number, i64 for type:integer)
 */

const RUST_KEYWORDS = new Set([
  'as', 'break', 'const', 'continue', 'crate', 'else', 'enum', 'extern',
  'false', 'fn', 'for', 'if', 'impl', 'in', 'let', 'loop', 'match', 'mod',
  'move', 'mut', 'pub', 'ref', 'return', 'self', 'Self', 'static', 'struct',
  'super', 'trait', 'true', 'type', 'unsafe', 'use', 'where', 'while', 'async',
  'await', 'dyn',
]);

function pascalCase(s) {
  return s.replace(/(?:^|[-_])(\w)/g, (_, c) => c.toUpperCase());
}

function snakeCase(s) {
  return s.replace(/([A-Z])/g, (_, c, i) => (i === 0 ? c.toLowerCase() : `_${c.toLowerCase()}`));
}

function safeFieldName(name) {
  const snake = snakeCase(name);
  return RUST_KEYWORDS.has(snake) ? `r#${snake}` : snake;
}

/**
 * Map a JSON Schema property to a Rust type expression.
 * Returns either a string (the Rust type) or { type: string, nullable: true }
 * when the property has a nullable type array like ["string", "null"].
 */
function propToRustType(prop, ctx) {
  // Handle type array with null — e.g. ["string", "null"] or ["null", "integer"]
  if (Array.isArray(prop.type) && prop.type.includes('null')) {
    const nonNullTypes = prop.type.filter((t) => t !== 'null');
    if (nonNullTypes.length === 1) {
      const inner = propToRustType({ ...prop, type: nonNullTypes[0] }, ctx);
      // inner is always a plain string here (single non-null type can't be nullable again)
      const innerType = typeof inner === 'object' ? inner.type : inner;
      return { type: innerType, nullable: true };
    }
    throw new Error(`unsupported nullable union: ${JSON.stringify(prop.type)}`);
  }
  if (prop.$ref) {
    if (prop.$ref.startsWith('#/$defs/')) {
      return pascalCase(prop.$ref.replace('#/$defs/', ''));
    }
    throw new Error(`unsupported $ref: ${prop.$ref} (file refs must be inlined before translation)`);
  }
  if (prop.enum && prop.type === 'string') {
    const enumName = ctx.allocateEnum(prop, ctx.path);
    return enumName;
  }
  if (prop.const !== undefined && prop.type === 'string') {
    return 'String';
  }
  if (prop.type === 'string') return 'String';
  if (prop.type === 'integer') return 'i64';
  if (prop.type === 'number') return 'f64';
  if (prop.type === 'boolean') return 'bool';
  if (prop.type === 'array') {
    const itemType = propToRustType(prop.items || { type: 'string' }, ctx);
    return `Vec<${itemType}>`;
  }
  if (prop.type === 'object') {
    if (prop.properties && Object.keys(prop.properties).length > 0) {
      throw new Error(`inline nested objects must be lifted to $defs (path: ${ctx.path})`);
    }
    if (prop.additionalProperties && prop.additionalProperties !== true) {
      const valueType = propToRustType(prop.additionalProperties, ctx);
      return `BTreeMap<String, ${valueType}>`;
    }
    return 'serde_json::Value';
  }
  return 'serde_json::Value';
}

/**
 * Emit a Rust struct from an object schema.
 */
function emitStruct(name, schema, ctx) {
  const required = new Set(schema.required || []);
  const props = schema.properties || {};

  const lines = [
    `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]`,
    `#[serde(rename_all = "camelCase")]`,
    `pub struct ${name} {`,
  ];

  for (const [propName, prop] of Object.entries(props)) {
    const fieldName = safeFieldName(propName);
    ctx.path = `${name}.${propName}`;
    const rustTypeRaw = propToRustType(prop, ctx);
    let rustType, nullable;
    if (typeof rustTypeRaw === 'object' && rustTypeRaw.nullable) {
      rustType = rustTypeRaw.type;
      nullable = true;
    } else {
      rustType = rustTypeRaw;
      nullable = false;
    }
    const isOption = !required.has(propName) || nullable;
    if (isOption) {
      rustType = `Option<${rustType}>`;
    }
    if (prop.description) {
      lines.push(`    /// ${prop.description.replace(/\n/g, ' ')}`);
    }
    if (isOption) {
      lines.push(`    #[serde(default, skip_serializing_if = "Option::is_none")]`);
    }
    lines.push(`    pub ${fieldName}: ${rustType},`);
  }

  lines.push(`}`);
  return lines.join('\n');
}

/**
 * Emit a Rust enum from a string-enum schema.
 */
function emitEnum(name, values) {
  const variants = values.map((v) => {
    const variant = pascalCase(v);
    return `    #[serde(rename = "${v}")]\n    ${variant},`;
  });
  return [
    `#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]`,
    `pub enum ${name} {`,
    ...variants,
    `}`,
  ].join('\n');
}

/**
 * Translate a top-level schema to Rust source. Returns the full module body.
 *
 * @param {object} schema - the parsed JSON Schema
 * @param {object} [opts]
 * @param {Map<string, string[]>} [opts.enumRegistry] - shared registry for de-duped enums across calls
 * @returns {string}
 */
export function schemaToRust(schema, opts = {}) {
  const enumRegistry = opts.enumRegistry || new Map();
  // Enums allocated by an EARLIER call over a shared registry were emitted then;
  // emitting them again here would define the same Rust enum twice.
  const emittedBefore = new Set(enumRegistry.keys());
  const ctx = {
    path: schema.title || 'Root',
    allocateEnum(prop, fieldPath) {
      // A declared `title` names the enum outright — the schema author owns the Rust name.
      if (typeof prop.title === 'string' && prop.title.length > 0) {
        const titled = pascalCase(prop.title);
        const existingTitled = enumRegistry.get(titled);
        if (existingTitled && JSON.stringify([...existingTitled].sort()) !== JSON.stringify([...prop.enum].sort())) {
          throw new Error(`enum title '${titled}' is already used with different values (path: ${fieldPath})`);
        }
        enumRegistry.set(titled, prop.enum);
        return titled;
      }
      const name = pascalCase(fieldPath.split('.').pop()) || 'Unnamed';
      const existing = enumRegistry.get(name);
      const sortedValues = [...prop.enum].sort();
      if (existing) {
        const existingSorted = [...existing].sort();
        if (JSON.stringify(existingSorted) === JSON.stringify(sortedValues)) {
          return name;
        }
        const altName = pascalCase(fieldPath.replace(/\./g, '-'));
        enumRegistry.set(altName, prop.enum);
        return altName;
      }
      enumRegistry.set(name, prop.enum);
      return name;
    },
  };

  const blocks = [];

  if (schema.$defs) {
    for (const [defName, defSchema] of Object.entries(schema.$defs)) {
      blocks.push(emitStruct(pascalCase(defName), defSchema, ctx));
    }
  }

  if (schema.type === 'object' && schema.properties) {
    blocks.push(emitStruct(schema.title || 'Root', schema, ctx));
  }

  for (const [name, values] of enumRegistry) {
    if (emittedBefore.has(name)) continue;
    blocks.push(emitEnum(name, values));
  }

  return blocks.join('\n\n');
}
