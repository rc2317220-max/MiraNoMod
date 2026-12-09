import json
from pathlib import Path
import tempfile
import unittest
import zipfile
from prepare_knowledge import collect, recipe_row

class KnowledgeTest(unittest.TestCase):
    def test_concrete_recipe(self):
        r={"type":"minecraft:crafting_shaped","pattern":["XX"],"key":{"X":"demo:log"},"result":{"id":"demo:part","count":4}}
        self.assertEqual(recipe_row("demo:r",r),"demo:r\tdemo:part\t4\thand\tdemo:log=2")
        r["key"]["X"]="#minecraft:logs"
        self.assertIsNone(recipe_row("demo:r",r))
    def test_archive_reference_and_exclusions(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"game.zip"
            with zipfile.ZipFile(p,"w") as z:
                z.writestr("data/demo/recipe/new.json",json.dumps({"type":"minecraft:crafting_shapeless","ingredients":["demo:a"],"result":{"id":"demo:b"}}))
                z.writestr("data/demo/tags/item/test.json",'{"values":["demo:a"]}')
                z.writestr("assets/demo/lang/pt_br.json",'{"item.demo.a":"A"}')
                z.writestr("saves/world/level.dat","private")
            pack,rows=collect(p,"26.3")
            self.assertEqual(len(pack["entries"]),3)
            self.assertEqual(len(rows),1)
            self.assertEqual(pack["authority"],"local_reference_only")
    def test_components_unsupported(self):
        self.assertIsNone(recipe_row("demo:r",{"type":"minecraft:crafting_shapeless","ingredients":["demo:a"],"result":{"id":"demo:b","components":{"x":1}}}))

if __name__=="__main__":
    unittest.main()
