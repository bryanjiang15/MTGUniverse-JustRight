"""Sample public mainline activity, excluding marked GitHub bots."""
import subprocess,json,collections
from pathlib import Path
for repo in ['phase-rs/phase','smallchao/SA-engine']:
    def get(endpoint):
        return json.loads(subprocess.check_output(['gh','api','repos/'+repo+'/'+endpoint]))
    commits=get('commits?per_page=100&until=2027-01-01T00:00:00Z&since=2026-10-03T00:00:00Z')
    counts=collections.Counter(c['author']['login'] for c in commits if c['author'] and c['author']['type']=='User')
    prs=[p for p in get('pulls?state=closed&per_page=30') if p['merged_at']][:5]
    reviewed=[p['number'] for p in prs if any(r['user']['type']=='User' and r['user']['login']!=p['user']['login'] and r['state']=='APPROVED' for r in get('pulls/'+str(p['number'])+'/reviews'))]
    data=dict(repo=repo,head=get('commits?per_page=1')[0]['sha'],sample=len(commits),accounts=counts,
        oldest=commits[-1]['commit']['committer']['date'] if commits else None,
        coauthor_lines=sum('co-authored-by:' in c['commit']['message'].lower() for c in commits),
        prs=[p['number'] for p in prs],approved=reviewed,
        releases=[x['published_at'] for x in get('releases?per_page=5')])
    print(data)
    path=Path('results/fidelity')
    path.mkdir(exist_ok=True)
    (path/(repo.split('/')[-1]+'.json')).write_text(json.dumps(data,indent=2))
