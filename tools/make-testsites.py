"""Creates crates/asobi-testsites/sites/: made-up answers in the shape the four test extensions expect.
Needs Pillow. Run from the repository root. The output is the same every time."""
import json,uuid,random,html
from PIL import Image,ImageDraw
random.seed(1); D='crates/asobi-testsites/sites/'
def w(n,s): open(D+n,'w',encoding='utf8').write(s)
junk=''.join(f'<li class="menu-item menu-item-{i}"><a class="nav-link px-2" href="/x/{i}">Menu {i}</a></li>' for i in range(150))
script='<script>'+'var a=[1,2,3];function f(x){return x*2}\n'*300+'</script>'
def page(b,h=''): return f'<!doctype html><html><head><title>t</title>{h}{script}</head><body class="c"><ul>{junk}</ul>{b}<footer>{junk}</footer></body></html>'
# MangaPill
it=lambda i:f'<div><a href="/manga/{i}/title-{i}" class="relative block"><figure><img data-src="https://cdn.example/c/{i}.jpg" alt="x"></figure></a><div class="flex"><a href="/manga/{i}/title-{i}"><div class="mt-3 font-black leading-tight line-clamp-2">Title {i}</div></a></div></div>'
w('pill_home.html',page('<div><div><h4>Trending Mangas</h4></div><div class="grid gap-3">'+''.join(map(it,range(60)))+'</div></div>'))
w('pill_manga.html',page('<div class="container"><div class="flex"><div><img data-src="https://cdn.example/c/1.jpg"></div><div><div><h1>Title 1</h1></div><div><p>A long description.</p></div><div><div><label>Type</label><div>manga</div></div><div><label>Status</label><div>publishing</div></div></div><div><a href="/search?genre=Action">Action</a><a href="/search?genre=Drama">Drama</a></div></div></div><div id="chapters"><div>'+''.join(f'<a class="border p-1" href="/chapters/1-{i}/title-1-chapter-{i}">Chapter {i}</a>' for i in range(300,0,-1))+'</div></div></div>'))
w('pill_chapter.html',page(''.join(f'<chapter-page><picture><img class="js-page" data-src="https://cdn.example/p/{i}.jpg"></picture></chapter-page>' for i in range(40))))
# Madara
card=lambda i:f'<div class="page-item-detail manga" data-post-id="{1000+i}"><div class="item-thumb" data-post-id="{1000+i}"><a href="https://mangasushi.org/manga/title-{i}/"><img data-src="https://mangasushi.org/c/{i}.jpg" class="lazy"></a></div><div class="item-summary"><div class="post-title font-title"><h3 class="h5"><a href="https://mangasushi.org/manga/title-{i}/">Title {i}</a></h3></div></div></div>'
w('madara_list.html',''.join(map(card,range(25))))
w('madara_manga.html',page(f'<div class="post-title"><h1>Title 1</h1></div><div id="manga-chapters-holder" data-id="1001"></div><input class="rating-post-id" value="1001"><div class="summary_image"><img data-src="https://mangasushi.org/c/1.jpg"></div><div class="author-content"><a>Author A</a></div><div class="artist-content"><a>Artist B</a></div><div class="genres-content"><a href="https://mangasushi.org/manga-genre/action/">Action</a></div><div class="post-status"><div class="summary-heading"><h5>Status</h5></div><div class="summary-content">OnGoing</div></div><div class="description-summary"><div class="summary__content"><p>Long <b>description</b> text.</p></div></div>','<link rel="shortlink" href="https://mangasushi.org/?p=1001">'))
w('madara_chapters.html','<ul class="main version-chap">'+''.join(f'<li class="wp-manga-chapter"><a href="https://mangasushi.org/manga/title-1/chapter-{i}/">Chapter {i}</a><span class="chapter-release-date"><i>January {1+i%28}, 2025</i></span></li>' for i in range(300,0,-1))+'</ul>')
w('madara_chapter.html',page('<div class="reading-content">'+''.join(f'<div class="page-break no-gaps"><img id="image-{i}" src="https://mangasushi.org/p/{i}.jpg" class="wp-manga-chapter-img"></div>' for i in range(40))+'</div>'))
# MangaDex
U=lambda:str(uuid.UUID(int=random.getrandbits(128),version=4))
tags=[{"id":U(),"type":"tag","attributes":{"name":{"en":f"Tag{j}"},"description":{},"group":random.choice(["genre","theme"]),"version":1},"relationships":[]} for j in range(70)]
def manga(i):
    m=str(uuid.UUID(int=(1<<100)+i,version=4))
    return {"id":m,"type":"manga","attributes":{"title":{"en":f"Dex Title {i}"},"altTitles":[{l:f"Alt {l} {i}"} for l in("ja","ja-ro","fr","es","ru","ko","zh","pt-br")],"description":{l:"Text about it. "*40 for l in("en","fr","es-la","pt-br")},"isLocked":False,"links":{"al":"1","mal":"2","raw":"https://x.example"},"originalLanguage":"ja","lastVolume":"","lastChapter":"","publicationDemographic":"shounen","status":"ongoing","year":2020,"contentRating":"safe","tags":random.sample(tags,8),"state":"published","chapterNumbersResetOnNewVolume":False,"createdAt":"2020-01-01T00:00:00+00:00","updatedAt":"2025-01-01T00:00:00+00:00","version":3,"availableTranslatedLanguages":["en","fr"],"latestUploadedChapter":U()},"relationships":[{"id":U(),"type":"author","attributes":{"name":"Auth"}},{"id":U(),"type":"artist","attributes":{"name":"Art"}},{"id":U(),"type":"cover_art","attributes":{"fileName":"c.jpg","volume":"1","locale":"ja"}}]}
pg=lambda d,l,o,t:json.dumps({"result":"ok","response":"collection","data":d,"limit":l,"offset":o,"total":t})
M=[manga(i) for i in range(20)]
w('dex_list.json',pg(M,20,0,1000)); w('dex_manga.json',json.dumps({"result":"ok","response":"entity","data":M[0]}))
def ch(i): return {"id":U(),"type":"chapter","attributes":{"volume":str(i//10+1),"chapter":str(i),"title":f"The chapter {i}","translatedLanguage":"en","externalUrl":None,"isUnavailable":False,"publishAt":"2024-01-01T00:00:00+00:00","readableAt":"2024-01-01T00:00:00+00:00","createdAt":"2024-01-01T00:00:00+00:00","updatedAt":"2024-01-01T00:00:00+00:00","pages":40,"version":3},"relationships":[{"id":U(),"type":"scanlation_group","attributes":{"name":"Group"}},{"id":M[0]["id"],"type":"manga"},{"id":U(),"type":"user","attributes":{"username":"u"}}]}
w('dex_feed.json',pg([ch(i) for i in range(500,0,-1)],500,0,500))
w('dex_aggregate.json',json.dumps({"result":"ok","volumes":{"1":{"volume":"1","count":10,"chapters":{str(i):{"chapter":str(i),"id":U(),"others":[],"count":1} for i in range(1,11)}}}}))
w('dex_statistics.json',json.dumps({"result":"ok","statistics":{M[0]["id"]:{"comments":None,"rating":{"average":8.1,"bayesian":8.0,"distribution":{str(k):k for k in range(1,11)}},"follows":5000}}}))
w('dex_home.json',json.dumps({"result":"ok","baseUrl":"https://node.mangadex.example","chapter":{"hash":"abc","data":[f"{i}-x.jpg" for i in range(40)],"dataSaver":[f"{i}-s.jpg" for i in range(40)]}}))
w('dex_cover.json',pg([],20,0,0))
# Shonen Jump+
sj='https://shonenjumpplus.com'
w('sj_list.html',page('<ul class="series-list">'+''.join(f'<li><a href="{sj}/episode/{9000+i}"><div class="series-list-thumb"><img data-src="https://cdn-img.shonenjumpplus.com/public/series-thumbnail/series-/{100+i}-abc.jpg"></div><h2 class="series-list-title">作品{i}</h2></a></li>' for i in range(100))+'</ul>'))
node=lambda i:{"node":{"databaseId":str(100+i),"title":f"作品{i}","thumbnailUri":"https://x.example/t.jpg","firstEpisode":{"permalink":f"{sj}/episode/{9000+i}"},"firstVolume":None,"latestEpisode":{"publishedAt":"2024-01-01T00:00:00Z"},"latestVolume":None,"likeCount":i}}
w('sj_search.json',json.dumps({"data":{"searchSeries":{"edges":[node(i) for i in range(30)]}}}))
w('sj_series.json',json.dumps({"data":{"series":{"databaseId":"100","title":"作品0","author":{"name":"作者"},"description":"説明","thumbnailUri":"https://x.example/t.jpg","firstEpisode":{"permalink":sj+"/episode/9000"},"firstVolume":None,"latestVolume":None,"episodes":{"totalCount":50},"volumes":{"totalCount":0}}}}))
w('sj_products.json',json.dumps([{"readable_product_id":str(9000+i),"title":f"[{i}話]","display_open_at":"2024-01-01T00:00:00Z","viewer_uri":f"{sj}/episode/{9000+i}","purchase_info":{"can_read":True,"unavailable":False,"has_purchased":False},"thumbnail_uri":None,"status":None} for i in range(50)]))
ep={"readableProduct":{"title":"x","pageStructure":{"choJuGiga":"baku","pages":[{"type":"main","src":f"https://cdn-ak-img.shonenjumpplus.com/public/page/2/{i}"} for i in range(40)]}}}
w('sj_episode.html',page(f'<script id="episode-json" type="text/json" data-value="{html.escape(json.dumps(ep))}"></script>'))
# images: a picture and its scrambled version (transposed 4x4 blocks)
W,H=557,800; im=Image.new('RGB',(W,H),'white'); d=ImageDraw.Draw(im)
for y in range(0,H,8): d.line([(0,y),(W,(y*3)%H)],fill=(y%255,(y*2)%255,90),width=3)
for k in range(16): d.ellipse([k*60,k*90,k*60+200,k*90+200],outline='black',width=5); d.text((k*60+90,k*90+90),str(k),fill='red')
im.save(D+'plain.jpg',quality=85)
bw,bh=W//32*8,H//32*8; s=im.copy()
for e in range(16):
    a,b=e%4,e//4; s.paste(im.crop((a*bw,b*bh,a*bw+bw,b*bh+bh)),(b*bw,a*bh))
s.save(D+'scrambled.jpg',quality=90)
