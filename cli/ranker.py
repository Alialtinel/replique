"""Train an 84-tree classifier and export just the split thresholds and leaf scores."""
from pathlib import Path
import numpy as np
import lightgbm as lgb
import json
def export(trees):
 def node(n):
  if 'leaf_value' in n:return [float(n['leaf_value'])]
  assert n['decision_type']=='<='
  return [n['split_feature'],n['threshold'],node(n['left_child']),node(n['right_child'])]
 return [node(t['tree_structure']) for t in trees]
if __name__=='__main__':
 d=np.load('training.npz')
 args=dict(objective='binary',verbosity=-1,learning_rate=.065,num_leaves=10,max_depth=5,min_data_in_leaf=14,lambda_l2=2,feature_fraction=.86,seed=483,num_threads=4,force_col_wise=True)
 model=lgb.train(args,lgb.Dataset(d['x'],label=d['y']),num_boost_round=84)
 Path('ranker.json').write_text(json.dumps(export(model.dump_model()['tree_info']),separators=(',',':')),encoding='utf8')

