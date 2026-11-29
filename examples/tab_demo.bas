10 REM TAB/SPC DEMO - try it with different --tab-size and --wrap-width
20 REM   vibe-basic examples/tab_demo.bas
30 REM   vibe-basic --tab-size 8 examples/tab_demo.bas
40 REM   vibe-basic --wrap-width 40 examples/tab_demo.bas
50 PRINT "1. A TABLE LAID OUT WITH TAB(0), TAB(1), TAB(2), TAB(3)"
60 PRINT TAB(0);"ITEM";TAB(1);"QTY";TAB(2);"PRICE";TAB(3);"TOTAL"
70 FOR I = 1 TO 3
80 READ N$, Q, P
90 PRINT TAB(0);N$;TAB(1);Q;TAB(2);P;TAB(3);Q*P
100 NEXT I
110 DATA "PEN", 3, 2, "BOOK", 1, 12, "BAG", 2, 25
120 PRINT
130 PRINT "2. A RULER: TAB(10), TAB(20), TAB(30)"
140 PRINT "|";TAB(10);"|";TAB(20);"|";TAB(30);"|"
150 PRINT
160 PRINT "3. TAB(50) AND SPC(50) WRAP AT THE WRAP WIDTH"
170 PRINT TAB(50);"X"
180 PRINT "[";SPC(50);"]"
