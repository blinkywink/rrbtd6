"""GameModelLoader.Load helper resolution (tools/sim_model/decode.py) on synthetic call sequences
shaped like 57.4's and 58.0's Load.

    python -I tools/tests/test_sim_model_helpers.py
"""
import importlib.util
from pathlib import Path
import sys
import types
import unittest

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS / "il2cpp"))
# resolve_helpers needs no disassembler; stand in for capstone where it isn't installed.
sys.modules.setdefault("capstone", types.ModuleType("capstone"))
spec = importlib.util.spec_from_file_location("sim_model_decode", TOOLS / "sim_model/decode.py")
decode = importlib.util.module_from_spec(spec)
spec.loader.exec_module(decode)

ARRAY, LIST, DICT, RECORDS, RECORDS2, RUNTIME = 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0x3F20
LINK_A, LINK_L, LINK_D = 0xB0, 0xB1, 0xB2
NAMES = {1: "GameModelLoader::Read_a_Int32_Array", 2: "GameModelLoader::Read_l_Single_List",
         3: "GameModelLoader::Read_String_v_Single_Dictionary", 10: "GameModelLoader::Set_v_GameModel_Fields",
         11: "GameModelLoader::Set_v_Model_Fields"}


def load(extra_before_set):
    """RUNTIME before the readers (as in every build), the create window, setters, links, RUNTIME."""
    return ([RUNTIME, RUNTIME, ARRAY, 1, ARRAY, ARRAY, LIST, 2, DICT, 3] + [RECORDS] * 3 + extra_before_set
            + [10, RUNTIME, 11, LINK_A, LINK_A, LINK_L, LINK_D, RUNTIME])


class ResolveHelpers(unittest.TestCase):
    def test_57_4_layout_has_no_extra_record_creator(self):
        # 57.4: the runtime helper follows CreateRecords twice, but is also called outside the window.
        create, link = decode.resolve_helpers(load([RUNTIME, RUNTIME]), NAMES)
        self.assertEqual(create, [ARRAY, LIST, DICT, RECORDS])
        self.assertEqual(link, [LINK_A, LINK_L, LINK_D])

    def test_58_0_second_record_creator_is_found(self):
        create, link = decode.resolve_helpers(load([RECORDS2] * 4 + [RUNTIME, RUNTIME]), NAMES)
        self.assertEqual(create, [ARRAY, LIST, DICT, RECORDS, RECORDS2])
        self.assertEqual(link, [LINK_A, LINK_L, LINK_D])

    def test_changed_layout_is_reported(self):
        with self.assertRaises(RuntimeError):
            decode.resolve_helpers([RUNTIME, 1, ARRAY, 10, LINK_A], NAMES)


if __name__ == "__main__":
    unittest.main()
