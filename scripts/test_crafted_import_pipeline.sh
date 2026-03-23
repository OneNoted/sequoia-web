#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[1/10] cargo fmt --all"
cargo fmt --all

echo "[2/10] cargo check --workspace"
cargo check --workspace

echo "[3/10] crafted hash decode regression"
cargo test -p sequoia-home-shared builder::encode::tests::test_v23_decode_crafted_slot_from_wynnbuilder_hash

echo "[4/10] crafted reconstruction regression"
cargo test -p sequoia-home-shared builder::crafting::tests::reconstruct_known_wynnbuilder_crafted_chestplate_vector

echo "[5/10] crafted warning regression (resolved path)"
cargo test -p sequoia-home-shared builder::calc::tests::crafted_vector_has_no_unresolved_warning_when_data_is_available

echo "[6/10] crafted warning regression (missing dataset path)"
cargo test -p sequoia-home-shared builder::calc::tests::crafted_vector_emits_unresolved_warning_when_dataset_is_missing

echo "[7/10] shared builder test suite"
cargo test -p sequoia-home-shared

echo "[8/10] server sync parser tests"
cargo test -p sequoia-home-server services::item_syncer

echo "[9/10] server crafting payload + fallback tests"
cargo test -p sequoia-home-server items::tests::

echo "[10/10] workspace smoke tests"
cargo test --workspace --no-fail-fast

if [[ "${LIVE_HTTP_SMOKE:-0}" == "1" ]]; then
  echo "[live] checking local API crafted-vector readiness"
  if ! command -v jq >/dev/null 2>&1; then
    echo "live smoke failed: jq is required"
    exit 1
  fi

  recipes_json="$(curl -fsS http://localhost:3000/api/crafting/recipes)"
  ingreds_json="$(curl -fsS http://localhost:3000/api/crafting/ingredients)"
  wb_map_json="$(curl -fsS http://localhost:3000/api/builder/wb-map)"

  recipes_count="$(jq 'length' <<<"$recipes_json")"
  ingreds_count="$(jq 'length' <<<"$ingreds_json")"
  wb_map_count="$(jq 'length' <<<"$wb_map_json")"

  has_recipe_615="$(jq '[.[] | select(.id == 615)] | length' <<<"$recipes_json")"
  missing_ingredient_ids="$(jq '[418, 446, 618] - ((map(.id) | unique) // [])' <<<"$ingreds_json")"

  echo "recipes=$recipes_count ingredients=$ingreds_count wb_map=$wb_map_count recipe615=$has_recipe_615 missing_ingredients=$missing_ingredient_ids"

  if [[ "$recipes_count" -le 0 || "$ingreds_count" -le 0 || "$wb_map_count" -le 0 ]]; then
    echo "live smoke failed: one or more API datasets are empty"
    exit 1
  fi
  if [[ "$has_recipe_615" -le 0 ]]; then
    echo "live smoke failed: crafted regression recipe 615 is missing"
    exit 1
  fi
  if [[ "$missing_ingredient_ids" != "[]" ]]; then
    echo "live smoke failed: crafted regression ingredient IDs missing: $missing_ingredient_ids"
    exit 1
  fi
fi

echo "crafted import pipeline passed"
