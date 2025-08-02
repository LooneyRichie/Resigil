import redis

r = redis.Redis(host='localhost', port=6380)

script = """
def main(a):
    return a
"""
if not script.endswith('\n'):
    script += '\n'

try:
    r.execute_command('AI.SCRIPTSET', 'test_script', 'CPU', 'SOURCE', script)
    r.execute_command('AI.TENSORSET', 'input_tensor', 'FLOAT', 1, 'VALUES', 42)
    r.execute_command('AI.SCRIPTRUN', 'test_script', 'main', 'INPUTS', 'input_tensor', 'OUTPUTS', 'output_tensor')
    result = r.execute_command('AI.TENSORGET', 'output_tensor', 'VALUES')
    print("✅ Success! Output:", result)
except Exception as e:
    print("❌ Error:", str(e))