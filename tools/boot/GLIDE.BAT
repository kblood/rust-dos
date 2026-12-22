rem For a machine with a Glide 2.x card. GLIDE2X.OVL has to lie in the root folder.
call T GLIDEW I586\GLIDE1.EXE log OUT\GLIDEW.LOG dump OUT\GLIDEW.BMP
call T GLIDEZ I586\GLIDE1.EXE quick zbuffer log OUT\GLIDEZ.LOG dump OUT\GLIDEZ.BMP
call T GCITY1 I586\CITY.EXE glide view 1 frames 60 dump OUT\GCITY1.BMP
call T GCITY2 I586\CITY.EXE glide view 2 frames 60 dump OUT\GCITY2.BMP
call T GCITY3 I586\CITY.EXE glide view 3 frames 60 dump OUT\GCITY3.BMP
call T GCITY4 I586\CITY.EXE glide view 4 frames 60 dump OUT\GCITY4.BMP
call T GCITY5 I586\CITY.EXE glide view 5 frames 60 dump OUT\GCITY5.BMP
call T GLOW1 I586\CITY.EXE glide low view 1 frames 60
rem The same views drawn by the processor, to compare.
call T SOFT1 I586\CITY.EXE view 1 frames 60
call T SOFTBIG1 I586\CITY.EXE 640x480 view 1 frames 60
